use crate::geom::RectPx;
use crate::render::Framebuffer;
use crate::world::World;
use anyhow::{bail, Context, Result};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::cookie::VoidCookie;
use x11rb::protocol::shm::ConnectionExt as _;
use x11rb::protocol::xproto::{
    ConnectionExt as _, CreateGCAux, Gcontext, ImageFormat, ImageOrder, VisualClass, Visualtype, Window,
};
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

/// Our framebuffer is XRGB8888 in native (little-endian) u32s. Accept only targets that read it
/// as-is: depth 24 or 32, LSB-first images, 32 bits per pixel, TrueColor ff0000/ff00/ff.
/// Returns the alpha bits to OR into every pixel (opaque under a compositor at depth 32).
pub fn check_format(depth: u8, order: ImageOrder, bits_per_pixel: Option<u8>, visual: Option<&Visualtype>) -> Result<u32> {
    let alpha = match depth {
        24 => 0,
        32 => 0xff00_0000,
        d => bail!("window depth {d} unsupported (need 24 or 32)"),
    };
    if order != ImageOrder::LSB_FIRST {
        bail!("X server image byte order {order:?} unsupported (need LSB_FIRST)");
    }
    match bits_per_pixel {
        Some(32) => {}
        b => bail!("depth {depth} pixmap format has {b:?} bits per pixel (need 32)"),
    }
    let Some(v) = visual else { bail!("window visual not found in the server setup") };
    if v.class != VisualClass::TRUE_COLOR || (v.red_mask, v.green_mask, v.blue_mask) != (0xff0000, 0xff00, 0xff) {
        bail!(
            "window visual {:?} masks {:06x}/{:06x}/{:06x} unsupported (need TrueColor ff0000/ff00/ff)",
            v.class,
            v.red_mask,
            v.green_mask,
            v.blue_mask
        );
    }
    Ok(alpha)
}

/// Alpha bits for `t` (see `check_format`). The outer error is an X failure (may be transient);
/// the inner one means the window's format is unsupported (permanent: respawning cannot help).
pub fn window_format(conn: &RustConnection, t: &Target) -> Result<Result<u32>> {
    let visual_id = conn.get_window_attributes(t.window)?.reply()?.visual;
    let setup = conn.setup();
    let visual = setup
        .roots
        .iter()
        .flat_map(|s| &s.allowed_depths)
        .flat_map(|d| &d.visuals)
        .find(|v| v.visual_id == visual_id);
    let bpp = setup.pixmap_formats.iter().find(|f| f.depth == t.depth).map(|f| f.bits_per_pixel);
    Ok(check_format(t.depth, setup.image_byte_order, bpp, visual))
}

/// Attached segment; detached from our side on drop.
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

/// Marks the segment for deletion on drop; the kernel frees it once every attachment is gone.
struct RmId(i32);

impl Drop for RmId {
    fn drop(&mut self) {
        unsafe {
            libc::shmctl(self.0, libc::IPC_RMID, std::ptr::null_mut());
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
    // Declared before `shm`, so it drops after it: IPC_RMID runs on every path, after the
    // server has attached (success) or after we detached (error).
    let _rm = RmId(id);
    let addr = unsafe { libc::shmat(id, std::ptr::null(), 0) };
    if addr as isize == -1 {
        bail!("shmat failed");
    }
    let mut shm = Shm { seg: 0, addr: addr as *mut u8 };
    shm.seg = conn.generate_id()?;
    // read_only: the server only reads from the segment (ShmPutImage).
    conn.shm_attach(shm.seg, id as u32, true)?.check()?;
    Ok(shm)
}

pub struct Presenter {
    window: Window,
    gc: Gcontext,
    depth: u8,
    w: i32,
    h: i32,
    alpha: u32,
    shm: Option<Shm>,
    /// The first put is checked so a depth/format problem fails at startup with a clear error.
    checked: bool,
}

impl Presenter {
    /// `alpha` comes from a successful `window_format(conn, t)`.
    pub fn new(conn: &RustConnection, t: &Target, alpha: u32) -> Result<Presenter> {
        let gc = conn.generate_id()?;
        conn.create_gc(gc, t.window, &CreateGCAux::new().graphics_exposures(0))?;
        let shm = match try_shm(conn, t.rect.w, t.rect.h) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("fishlock: XShm unavailable ({e:#}), using PutImage");
                None
            }
        };
        let r = t.rect;
        eprintln!(
            "fishlock: window 0x{:x} {}x{}+{}+{} depth {}, XShm {}",
            t.window,
            r.w,
            r.h,
            r.x,
            r.y,
            t.depth,
            if shm.is_some() { "on" } else { "off" }
        );
        Ok(Presenter { window: t.window, gc, depth: t.depth, w: r.w, h: r.h, alpha, shm, checked: false })
    }

    pub fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    fn sent(&mut self, cookie: VoidCookie<'_, RustConnection>) -> Result<()> {
        if self.checked {
            // Unchecked: an error arrives later as Event::Error in the saver loop.
            drop(cookie);
        } else {
            cookie.check().context("first image upload failed (depth/visual mismatch?)")?;
            self.checked = true;
        }
        Ok(())
    }

    pub fn push(&mut self, conn: &RustConnection, fb: &Framebuffer, rects: &[RectPx]) -> Result<()> {
        assert_eq!((fb.w, fb.h), (self.w, self.h));
        for r in rects {
            debug_assert!(
                r.x >= 0 && r.y >= 0 && r.w > 0 && r.h > 0 && r.right() <= fb.w && r.bottom() <= fb.h,
                "dirty rect {r:?} outside {}x{}",
                fb.w,
                fb.h
            );
        }
        let alpha = self.alpha;
        if let Some(addr) = self.shm.as_ref().map(|s| s.addr) {
            let seg = self.shm.as_ref().map_or(0, |s| s.seg);
            for r in rects {
                for y in r.y..r.bottom() {
                    let start = (y * fb.w + r.x) as usize;
                    let src = &fb.px[start..start + r.w as usize];
                    unsafe {
                        if alpha == 0 {
                            std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, addr.add(start * 4), r.w as usize * 4);
                        } else {
                            let dst = addr.add(start * 4) as *mut u32;
                            for (i, p) in src.iter().enumerate() {
                                dst.add(i).write_unaligned(p | alpha);
                            }
                        }
                    }
                }
                let cookie = conn.shm_put_image(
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
                    seg,
                    0,
                )?;
                self.sent(cookie)?;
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
                            data.extend_from_slice(&(p | alpha).to_le_bytes());
                        }
                    }
                    let cookie = conn.put_image(ImageFormat::Z_PIXMAP, self.window, self.gc, r.w as u16, rows as u16, r.x as i16, y0 as i16, 0, self.depth, &data)?;
                    self.sent(cookie)?;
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

    fn visual(class: VisualClass, masks: (u32, u32, u32)) -> Visualtype {
        Visualtype {
            visual_id: 33,
            class,
            bits_per_rgb_value: 8,
            colormap_entries: 256,
            red_mask: masks.0,
            green_mask: masks.1,
            blue_mask: masks.2,
        }
    }

    #[test]
    fn pixel_format_checks() {
        let rgb = visual(VisualClass::TRUE_COLOR, (0xff0000, 0xff00, 0xff));
        let lsb = ImageOrder::LSB_FIRST;
        assert_eq!(check_format(24, lsb, Some(32), Some(&rgb)).unwrap(), 0);
        assert_eq!(check_format(32, lsb, Some(32), Some(&rgb)).unwrap(), 0xff00_0000);
        assert!(check_format(16, lsb, Some(16), Some(&rgb)).is_err());
        assert!(check_format(24, ImageOrder::MSB_FIRST, Some(32), Some(&rgb)).is_err());
        assert!(check_format(24, lsb, Some(24), Some(&rgb)).is_err());
        assert!(check_format(24, lsb, None, Some(&rgb)).is_err());
        assert!(check_format(24, lsb, Some(32), None).is_err());
        let bgr = visual(VisualClass::TRUE_COLOR, (0xff, 0xff00, 0xff0000));
        assert!(check_format(24, lsb, Some(32), Some(&bgr)).is_err());
        let direct = visual(VisualClass::DIRECT_COLOR, (0xff0000, 0xff00, 0xff));
        assert!(check_format(24, lsb, Some(32), Some(&direct)).is_err());
    }
}
