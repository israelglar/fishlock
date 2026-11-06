use crate::geom::RectPx;
use crate::render::Framebuffer;
use crate::world::World;
use anyhow::{bail, Result};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::shm::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, CreateGCAux, Gcontext, ImageFormat, Window};
use x11rb::rust_connection::RustConnection;

/// The saver window, in root coordinates (it is a child of xsecurelock's window).
pub struct Target {
    pub window: Window,
    pub root: Window,
    pub rect: RectPx,
    pub depth: u8,
}

pub fn locate(conn: &RustConnection, window: Window) -> Result<Target> {
    let g = conn.get_geometry(window)?.reply()?;
    let t = conn.translate_coordinates(window, g.root, 0, 0)?.reply()?;
    Ok(Target {
        window,
        root: g.root,
        rect: RectPx::new(t.dst_x as i32, t.dst_y as i32, g.width as i32, g.height as i32),
        depth: g.depth,
    })
}

/// Screen with the largest overlap with the window.
pub fn pick_screen(world: &World, rect: &RectPx) -> Option<usize> {
    world
        .screens
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.px.intersect(rect).map(|r| (r.area(), std::cmp::Reverse(i))))
        .max()
        .map(|(_, std::cmp::Reverse(i))| i)
}

struct Shm {
    seg: u32,
    addr: *mut u8,
}

impl Drop for Shm {
    fn drop(&mut self) {
        unsafe {
            libc::shmdt(self.addr as *const libc::c_void);
        }
    }
}

fn try_shm(conn: &RustConnection, w: i32, h: i32) -> Result<Shm> {
    conn.shm_query_version()?.reply()?;
    let size = w as usize * h as usize * 4;
    let id = unsafe { libc::shmget(libc::IPC_PRIVATE, size, libc::IPC_CREAT | 0o600) };
    if id < 0 {
        bail!("shmget failed");
    }
    let addr = unsafe { libc::shmat(id, std::ptr::null(), 0) };
    if addr as isize == -1 {
        unsafe { libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
        bail!("shmat failed");
    }
    let shm = Shm { seg: conn.generate_id()?, addr: addr as *mut u8 };
    let attached = conn.shm_attach(shm.seg, id as u32, false)?.check();
    // Mark for deletion now; the kernel frees it once both sides detach.
    unsafe { libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    attached?;
    Ok(shm)
}

pub struct Presenter {
    window: Window,
    gc: Gcontext,
    depth: u8,
    w: i32,
    h: i32,
    shm: Option<Shm>,
}

impl Presenter {
    pub fn new(conn: &RustConnection, t: &Target) -> Result<Presenter> {
        let gc = conn.generate_id()?;
        conn.create_gc(gc, t.window, &CreateGCAux::new().graphics_exposures(0))?;
        let shm = match try_shm(conn, t.rect.w, t.rect.h) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("fishlock: XShm unavailable ({e:#}), using PutImage");
                None
            }
        };
        Ok(Presenter { window: t.window, gc, depth: t.depth, w: t.rect.w, h: t.rect.h, shm })
    }

    pub fn push(&mut self, conn: &RustConnection, fb: &Framebuffer, rects: &[RectPx]) -> Result<()> {
        assert_eq!((fb.w, fb.h), (self.w, self.h));
        if let Some(shm) = &self.shm {
            for r in rects {
                for y in r.y..r.bottom() {
                    let start = (y * fb.w + r.x) as usize;
                    let src = &fb.px[start..start + r.w as usize];
                    unsafe {
                        std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, shm.addr.add(start * 4), r.w as usize * 4);
                    }
                }
                conn.shm_put_image(
                    self.window,
                    self.gc,
                    self.w as u16,
                    self.h as u16,
                    r.x as u16,
                    r.y as u16,
                    r.w as u16,
                    r.h as u16,
                    r.x as i16,
                    r.y as i16,
                    self.depth,
                    ImageFormat::Z_PIXMAP.into(),
                    false,
                    shm.seg,
                    0,
                )?;
            }
            // Round trip: the server has read the segment before we overwrite it next frame.
            conn.get_input_focus()?.reply()?;
        } else {
            let max = conn.maximum_request_bytes().saturating_sub(64);
            for r in rects {
                let rows_per = (max / (r.w as usize * 4)).max(1) as i32;
                let mut y0 = r.y;
                while y0 < r.bottom() {
                    let rows = rows_per.min(r.bottom() - y0);
                    let mut data = Vec::with_capacity((r.w * rows * 4) as usize);
                    for y in y0..y0 + rows {
                        let start = (y * fb.w + r.x) as usize;
                        for p in &fb.px[start..start + r.w as usize] {
                            data.extend_from_slice(&p.to_le_bytes());
                        }
                    }
                    conn.put_image(ImageFormat::Z_PIXMAP, self.window, self.gc, r.w as u16, rows as u16, r.x as i16, y0 as i16, 0, self.depth, &data)?;
                    y0 += rows;
                }
            }
            conn.flush()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn picks_screen_by_overlap() {
        let (m, c) = fixtures::by_name("docked").unwrap();
        let w = World::build(&m, &c);
        assert_eq!(pick_screen(&w, &RectPx::new(2560, 1440, 2560, 1600)), Some(2));
        assert_eq!(pick_screen(&w, &RectPx::new(0, 0, 2560, 1440)), Some(0));
        assert_eq!(pick_screen(&w, &RectPx::new(0, 2000, 100, 100)), None);
    }
}
