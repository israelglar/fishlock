use crate::geom::RectPx;
use crate::render::Framebuffer;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

pub fn write_png(path: &Path, fb: &Framebuffer) -> anyhow::Result<()> {
    let mut enc = png::Encoder::new(BufWriter::new(File::create(path)?), fb.w as u32, fb.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header()?;
    let data: Vec<u8> = fb.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    w.write_image_data(&data)?;
    Ok(())
}

/// All screens at their X root positions, downscaled by `k`.
pub fn overview(frames: &[(RectPx, Framebuffer)], k: i32) -> Framebuffer {
    let w = frames.iter().map(|(r, _)| r.right()).max().unwrap_or(0) / k;
    let h = frames.iter().map(|(r, _)| r.bottom()).max().unwrap_or(0) / k;
    let mut out = Framebuffer::new(w, h);
    out.fill_rect(out.bounds(), 0x202020);
    for (r, fb) in frames {
        for y in 0..fb.h / k {
            for x in 0..fb.w / k {
                let (ox, oy) = (r.x / k + x, r.y / k + y);
                if ox < w && oy < h {
                    out.px[(oy * w + ox) as usize] = fb.get(x * k, y * k);
                }
            }
        }
    }
    out
}
