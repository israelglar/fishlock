//! Art-resolution canvas. The pixel renderer composes each frame here, one cell per art pixel
//! (6 device px on external screens, 11 on the laptop), compares it with the previous frame in
//! 4x4 tiles and scales up only the tiles that changed. Damage is therefore exact instead of
//! guessed from bounding boxes. Ports the mockup's `put`, `blend`, `glow`, `poly` and `line`;
//! the mockup's `onlyFar`/`marking` globals become the separate `_far` / `_near` methods.

use crate::geom::RectPx;
use crate::noise::bayer;
use crate::render::pixel::light::{hex, mix, pack, Rgb};
use crate::render::Framebuffer;

/// Edge of a diff tile, art px.
pub const TILE: i32 = 4;

/// `poly` ignores anything beyond this many art px from the origin: no canvas is that big, and
/// it keeps a corrupt polygon from running millions of callbacks.
const POLY_LIMIT: f64 = 4096.0;
/// Most steps and widest stroke a single `line` will take.
const LINE_MAX_STEPS: f64 = 20_000.0;
const LINE_MAX_WIDTH: i32 = 512;
/// Largest glow radius that is honoured.
const GLOW_MAX_R: i32 = 512;

#[derive(Clone, Debug)]
pub struct Canvas {
    pub w: i32,
    pub h: i32,
    /// `0x00RRGGBB`, row-major.
    px: Vec<u32>,
    /// Static scenery that far things (fish, bubbles) pass behind.
    near: Vec<bool>,
}

impl Canvas {
    /// Non-positive sizes give an empty canvas on which every operation does nothing.
    pub fn new(w: i32, h: i32) -> Canvas {
        let (w, h) = if w > 0 && h > 0 { (w, h) } else { (0, 0) };
        let n = w as usize * h as usize;
        Canvas { w, h, px: vec![0; n], near: vec![false; n] }
    }

    fn idx(&self, x: i32, y: i32) -> Option<usize> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            None
        } else {
            Some(y as usize * self.w as usize + x as usize)
        }
    }

    pub fn get(&self, x: i32, y: i32) -> u32 {
        self.idx(x, y).map_or(0, |i| self.px[i])
    }

    pub fn is_near(&self, x: i32, y: i32) -> bool {
        self.idx(x, y).is_some_and(|i| self.near[i])
    }

    /// Plain write; leaves the near mask alone.
    pub fn put(&mut self, x: i32, y: i32, c: Rgb) {
        if let Some(i) = self.idx(x, y) {
            self.px[i] = pack(c);
        }
    }

    /// Write and mark the pixel as scenery that far things pass behind.
    pub fn put_near(&mut self, x: i32, y: i32, c: Rgb) {
        if let Some(i) = self.idx(x, y) {
            self.px[i] = pack(c);
            self.near[i] = true;
        }
    }

    /// Write only where the near mask is clear.
    pub fn put_far(&mut self, x: i32, y: i32, c: Rgb) {
        if let Some(i) = self.idx(x, y) {
            if !self.near[i] {
                self.px[i] = pack(c);
            }
        }
    }

    /// Lerp towards `c`; `a` is clamped to 0..1 (NaN does nothing).
    pub fn blend(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if let Some(i) = self.idx(x, y) {
            self.blend_at(i, c, a);
        }
    }

    /// `blend` only where the near mask is clear.
    pub fn blend_far(&mut self, x: i32, y: i32, c: Rgb, a: f32) {
        if let Some(i) = self.idx(x, y) {
            if !self.near[i] {
                self.blend_at(i, c, a);
            }
        }
    }

    fn blend_at(&mut self, i: usize, c: Rgb, a: f32) {
        if a.is_nan() {
            return;
        }
        self.px[i] = pack(mix(hex(self.px[i]), c, f64::from(a.clamp(0.0, 1.0))));
    }

    /// Soft round light, the mockup's `glow`: quadratic falloff, quantised to sixths with a
    /// Bayer dither on canvas coordinates so the edge reads as pixel art, not a gradient.
    pub fn glow(&mut self, cx: i32, cy: i32, r: i32, c: Rgb, a: f64) {
        if r <= 0 || self.w == 0 {
            return;
        }
        let r = r.min(GLOW_MAX_R);
        for y in -r..=r {
            let py = cy.saturating_add(y);
            if py < 0 || py >= self.h {
                continue;
            }
            for x in -r..=r {
                let px = cx.saturating_add(x);
                let d = f64::from(x).hypot(f64::from(y)) / f64::from(r);
                if d < 1.0 {
                    let v = (1.0 - d) * (1.0 - d) * a;
                    let q = (v * 6.0 + bayer(px, py) * 0.9).floor() / 6.0;
                    if q > 0.0 {
                        self.blend(px, py, c, q.min(0.8) as f32);
                    }
                }
            }
        }
    }

    /// Pixels and mask; reallocates only when the size differs.
    pub fn copy_from(&mut self, other: &Canvas) {
        if (self.w, self.h) != (other.w, other.h) {
            self.w = other.w;
            self.h = other.h;
            self.px = other.px.clone();
            self.near = other.near.clone();
        } else {
            self.px.copy_from_slice(&other.px);
            self.near.copy_from_slice(&other.near);
        }
    }

    /// Changed regions against `prev`, art px: changed 4x4 tiles joined into horizontal runs,
    /// and runs of equal x and width on adjacent tile rows joined vertically. Sorted by y, then
    /// x. A different size returns the whole canvas. The near mask is not compared.
    pub fn diff(&self, prev: &Canvas) -> Vec<RectPx> {
        if (self.w, self.h) != (prev.w, prev.h) {
            return if self.w > 0 { vec![RectPx::new(0, 0, self.w, self.h)] } else { vec![] };
        }
        let w = self.w as usize;
        let tiles_x = (self.w + TILE - 1) / TILE;
        let tiles_y = (self.h + TILE - 1) / TILE;
        let mut out: Vec<RectPx> = Vec::new();
        // Indices in `out` of the rects whose last tile row is the previous one.
        let mut open: Vec<usize> = Vec::new();
        let mut next_open: Vec<usize> = Vec::new();
        for ty in 0..tiles_y {
            let y0 = (ty * TILE) as usize;
            let y1 = (((ty + 1) * TILE).min(self.h)) as usize;
            next_open.clear();
            // One slice compare per tile row skips the unchanged rows in a single pass.
            if self.px[y0 * w..y1 * w] != prev.px[y0 * w..y1 * w] {
                let mut tx = 0;
                while tx < tiles_x {
                    if !self.tile_differs(prev, tx, y0, y1) {
                        tx += 1;
                        continue;
                    }
                    let start = tx;
                    while tx < tiles_x && self.tile_differs(prev, tx, y0, y1) {
                        tx += 1;
                    }
                    let x = start * TILE;
                    let rw = (tx * TILE).min(self.w) - x;
                    let joined = open.iter().copied().find(|&i| out[i].x == x && out[i].w == rw);
                    match joined {
                        Some(i) => {
                            out[i].h = y1 as i32 - out[i].y;
                            next_open.push(i);
                        }
                        None => {
                            out.push(RectPx::new(x, y0 as i32, rw, (y1 - y0) as i32));
                            next_open.push(out.len() - 1);
                        }
                    }
                }
            }
            std::mem::swap(&mut open, &mut next_open);
        }
        out.sort_by_key(|r| (r.y, r.x));
        out
    }

    fn tile_differs(&self, prev: &Canvas, tx: i32, y0: usize, y1: usize) -> bool {
        let w = self.w as usize;
        let x0 = (tx * TILE) as usize;
        let x1 = (((tx + 1) * TILE).min(self.w)) as usize;
        (y0..y1).any(|y| self.px[y * w + x0..y * w + x1] != prev.px[y * w + x0..y * w + x1])
    }

    /// Writes art-px rect `r` to the device rect `r * art`, clipped to the framebuffer and to
    /// the canvas (which can be a column or row larger than `fb / art`). One device row is built
    /// per art row and copied `art` times.
    pub fn upscale(&self, r: RectPx, art: i32, fb: &mut Framebuffer) {
        if art < 1 || fb.w <= 0 || fb.h <= 0 {
            return;
        }
        let Some(r) = r.intersect(&RectPx::new(0, 0, self.w, self.h)) else { return };
        let art64 = i64::from(art);
        // Art cells that start inside the framebuffer.
        let ax1 = i64::from(r.right()).min((i64::from(fb.w) + art64 - 1) / art64) as i32;
        let ay1 = i64::from(r.bottom()).min((i64::from(fb.h) + art64 - 1) / art64) as i32;
        if ax1 <= r.x || ay1 <= r.y {
            return;
        }
        let dx0 = (r.x * art) as usize;
        let dx1 = (i64::from(ax1) * art64).min(i64::from(fb.w)) as usize;
        let fw = fb.w as usize;
        let mut row = vec![0u32; dx1 - dx0];
        for ay in r.y..ay1 {
            let src = ay as usize * self.w as usize;
            for ax in r.x..ax1 {
                let a = (ax * art) as usize - dx0;
                let b = (a + art as usize).min(row.len());
                row[a..b].fill(self.px[src + ax as usize]);
            }
            let dy0 = (ay * art) as usize;
            let dy1 = (i64::from(ay + 1) * art64).min(i64::from(fb.h)) as usize;
            for dy in dy0..dy1 {
                fb.px[dy * fw + dx0..dy * fw + dx1].copy_from_slice(&row);
            }
        }
    }
}

/// JS `Math.round`: halves go up.
pub(crate) fn round_half_up(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// Scanline polygon fill, the mockup's `poly`: even-odd rule sampled at pixel centres, calling
/// `f(x, y)` for every covered cell. Non-finite points draw nothing; coordinates are clamped to
/// +-4096 so the work is bounded.
pub fn poly(pts: &[(f64, f64)], mut f: impl FnMut(i32, i32)) {
    if pts.len() < 3 || pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
        return;
    }
    let y0 = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min).floor().max(-POLY_LIMIT);
    let y1 = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).min(POLY_LIMIT);
    let mut xs: Vec<f64> = Vec::with_capacity(pts.len());
    let mut y = y0 as i32;
    while f64::from(y) <= y1 {
        let yc = f64::from(y) + 0.5;
        xs.clear();
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if (a.1 <= yc) != (b.1 <= yc) {
                xs.push(a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0));
            }
        }
        xs.sort_by(f64::total_cmp);
        for pair in xs.chunks_exact(2) {
            let from = round_half_up(pair[0]).max(-POLY_LIMIT);
            let to = pair[1].min(POLY_LIMIT);
            let mut x = from as i32;
            while f64::from(x) < to {
                f(x, y);
                x += 1;
            }
        }
        y += 1;
    }
}

/// Thick line, the mockup's `line`: a horizontal stroke `w` cells wide stamped along the path.
/// `f(x, y, k)` gets `k` in 0..=1 across the width. Non-finite input draws nothing; steps and
/// width are capped.
pub fn line(x0: f64, y0: f64, x1: f64, y1: f64, w: i32, mut f: impl FnMut(i32, i32, f64)) {
    if ![x0, y0, x1, y1].iter().all(|v| v.is_finite()) || w <= 0 {
        return;
    }
    let w = w.min(LINE_MAX_WIDTH);
    let n = (x1 - x0).abs().max((y1 - y0).abs()).ceil().clamp(1.0, LINE_MAX_STEPS);
    let denom = if w > 1 { f64::from(w - 1) } else { 1.0 };
    let steps = n as i32;
    for i in 0..=steps {
        let t = f64::from(i) / n;
        let x = x0 + (x1 - x0) * t;
        let y = y0 + (y1 - y0) * t;
        let yr = round_half_up(y) as i32;
        for k in 0..w {
            f(round_half_up(x - f64::from(w) / 2.0 + f64::from(k)) as i32, yr, f64::from(k) / denom);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use std::time::Instant;

    const RED: Rgb = [255.0, 0.0, 0.0];
    const GREEN: Rgb = [0.0, 255.0, 0.0];

    fn rnd(rng: &mut Rng, n: i32) -> i32 {
        (rng.next_u64() % n as u64) as i32
    }

    fn colour(rng: &mut Rng) -> Rgb {
        [1.0 + rnd(rng, 255) as f32, rnd(rng, 256) as f32, rnd(rng, 256) as f32]
    }

    fn covered(rects: &[RectPx], x: i32, y: i32) -> bool {
        rects.iter().any(|r| x >= r.x && x < r.right() && y >= r.y && y < r.bottom())
    }

    fn tile_changed(a: &Canvas, b: &Canvas, tx: i32, ty: i32) -> bool {
        for y in ty * TILE..((ty + 1) * TILE).min(a.h) {
            for x in tx * TILE..((tx + 1) * TILE).min(a.w) {
                if a.get(x, y) != b.get(x, y) {
                    return true;
                }
            }
        }
        false
    }

    /// Every rect is inside the canvas, tile aligned, and each tile of it holds a change.
    fn check_rects(a: &Canvas, b: &Canvas, rects: &[RectPx]) {
        for r in rects {
            assert!(r.x >= 0 && r.y >= 0 && r.right() <= a.w && r.bottom() <= a.h && !r.is_empty(), "{r:?}");
            assert!(r.x % TILE == 0 && r.y % TILE == 0, "{r:?}");
            assert!(r.right() % TILE == 0 || r.right() == a.w, "{r:?}");
            assert!(r.bottom() % TILE == 0 || r.bottom() == a.h, "{r:?}");
            for ty in r.y / TILE..(r.bottom() + TILE - 1) / TILE {
                for tx in r.x / TILE..(r.right() + TILE - 1) / TILE {
                    assert!(tile_changed(a, b, tx, ty), "unchanged tile {tx},{ty} in {r:?}");
                }
            }
        }
        for (i, p) in rects.iter().enumerate() {
            for q in &rects[i + 1..] {
                assert!(p.intersect(q).is_none(), "{p:?} overlaps {q:?}");
            }
        }
    }

    #[test]
    fn equal_canvases_have_no_diff() {
        let mut a = Canvas::new(37, 21);
        a.put(5, 5, RED);
        let b = a.clone();
        assert!(a.diff(&b).is_empty());
    }

    #[test]
    fn single_pixel_edits_are_covered() {
        let mut rng = Rng::new(7);
        for (w, h) in [(1, 1), (3, 5), (4, 4), (17, 9), (30, 31), (427, 240)] {
            let a = Canvas::new(w, h);
            let mut spots = vec![(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)];
            for _ in 0..60 {
                spots.push((rnd(&mut rng, w), rnd(&mut rng, h)));
            }
            for (x, y) in spots {
                let mut b = a.clone();
                let c = colour(&mut rng);
                b.put(x, y, c);
                let d = a.diff(&b);
                assert!(covered(&d, x, y), "{w}x{h} edit {x},{y}: {d:?}");
                assert_eq!(d.len(), 1);
                check_rects(&a, &b, &d);
            }
        }
    }

    #[test]
    fn multi_edit_rects_are_disjoint_in_bounds_and_cover_changes() {
        let mut rng = Rng::new(99);
        for _ in 0..200 {
            let (w, h) = (1 + rnd(&mut rng, 60), 1 + rnd(&mut rng, 40));
            let a = Canvas::new(w, h);
            let mut b = a.clone();
            let mut edits = vec![];
            for _ in 0..1 + rnd(&mut rng, 40) {
                let (x, y) = (rnd(&mut rng, w), rnd(&mut rng, h));
                let c = colour(&mut rng);
                b.put(x, y, c);
                edits.push((x, y));
            }
            let d = a.diff(&b);
            check_rects(&a, &b, &d);
            for (x, y) in edits {
                assert!(covered(&d, x, y));
            }
            let sorted = d.windows(2).all(|p| (p[0].y, p[0].x) <= (p[1].y, p[1].x));
            assert!(sorted, "{d:?}");
        }
    }

    #[test]
    fn equal_runs_on_adjacent_rows_join_unequal_do_not() {
        let a = Canvas::new(16, 16);
        let mut b = a.clone();
        for x in [5, 9, 13] {
            b.put(x, 1, RED);
            b.put(x, 6, RED);
        }
        assert_eq!(a.diff(&b), vec![RectPx::new(4, 0, 12, 8)]);

        let mut c = a.clone();
        for x in [5, 9, 13] {
            c.put(x, 1, RED);
        }
        for x in [5, 9] {
            c.put(x, 6, RED);
        }
        assert_eq!(a.diff(&c), vec![RectPx::new(4, 0, 12, 4), RectPx::new(4, 4, 8, 4)]);

        let mut e = a.clone();
        e.put(1, 1, RED);
        e.put(13, 6, RED);
        assert_eq!(a.diff(&e), vec![RectPx::new(0, 0, 4, 4), RectPx::new(12, 4, 4, 4)]);
    }

    #[test]
    fn different_sizes_diff_to_the_whole_canvas() {
        let a = Canvas::new(10, 7);
        let b = Canvas::new(11, 7);
        assert_eq!(a.diff(&b), vec![RectPx::new(0, 0, 10, 7)]);
    }

    fn fill_pattern(c: &mut Canvas) {
        for y in 0..c.h {
            for x in 0..c.w {
                c.put(x, y, [(x % 256) as f32, (y % 256) as f32, ((x * 7 + y * 3) % 256) as f32]);
            }
        }
    }

    const SENTINEL: u32 = 0xdead_beef;

    fn full_upscale(art: i32, fw: i32, fh: i32) {
        let mut c = Canvas::new((fw + art - 1) / art, (fh + art - 1) / art);
        fill_pattern(&mut c);
        let mut fb = Framebuffer::new(fw, fh);
        fb.px.fill(SENTINEL);
        c.upscale(RectPx::new(0, 0, c.w, c.h), art, &mut fb);
        for y in 0..fh {
            for x in 0..fw {
                assert_eq!(fb.get(x, y), c.get(x / art, y / art), "art {art} at {x},{y}");
            }
        }
    }

    #[test]
    fn upscale_fills_and_clips() {
        full_upscale(6, 2560, 1440);
        full_upscale(11, 2560, 1440);
        full_upscale(6, 13, 7);
    }

    #[test]
    fn upscale_partial_rect_leaves_the_rest() {
        let mut c = Canvas::new(40, 30);
        fill_pattern(&mut c);
        let mut fb = Framebuffer::new(240, 180);
        fb.px.fill(SENTINEL);
        c.upscale(RectPx::new(10, 10, 5, 5), 6, &mut fb);
        let mut n = 0;
        for y in 0..180 {
            for x in 0..240 {
                let inside = (60..90).contains(&x) && (60..90).contains(&y);
                assert_eq!(fb.get(x, y) != SENTINEL, inside, "{x},{y}");
                n += inside as i32;
            }
        }
        assert_eq!(n, 900);
        // A rect sticking out of the canvas is clipped and an art of 0 does nothing.
        c.upscale(RectPx::new(-5, -5, 200, 200), 0, &mut fb);
        c.upscale(RectPx::new(35, 25, 100, 100), 6, &mut fb);
    }

    #[test]
    fn near_mask_blocks_far_writes_only() {
        let mut c = Canvas::new(4, 4);
        c.put_near(1, 1, RED);
        assert!(c.is_near(1, 1));
        c.put_far(1, 1, GREEN);
        assert_eq!(c.get(1, 1), 0xff0000);
        c.blend_far(1, 1, GREEN, 1.0);
        assert_eq!(c.get(1, 1), 0xff0000);
        c.blend(1, 1, GREEN, 1.0);
        assert_eq!(c.get(1, 1), 0x00ff00);
        assert!(c.is_near(1, 1));
        c.put(1, 1, RED);
        assert!(c.is_near(1, 1));
        c.put_far(2, 2, GREEN);
        assert_eq!(c.get(2, 2), 0x00ff00);
        assert!(!c.is_near(2, 2));
        c.blend_far(2, 2, RED, 0.5);
        assert_eq!(c.get(2, 2), 0x808000);
    }

    #[test]
    fn blend_clamps_alpha() {
        let mut c = Canvas::new(2, 2);
        c.blend(0, 0, RED, 7.0);
        assert_eq!(c.get(0, 0), 0xff0000);
        c.blend(0, 0, GREEN, -3.0);
        assert_eq!(c.get(0, 0), 0xff0000);
        c.blend(0, 0, GREEN, f32::NAN);
        assert_eq!(c.get(0, 0), 0xff0000);
    }

    #[test]
    fn copy_from_copies_pixels_and_mask_and_resizes() {
        let mut a = Canvas::new(5, 5);
        a.put_near(2, 3, RED);
        a.put(0, 0, GREEN);
        let mut b = Canvas::new(5, 5);
        b.copy_from(&a);
        assert_eq!(b.get(2, 3), 0xff0000);
        assert!(b.is_near(2, 3) && !b.is_near(0, 0));
        assert!(a.diff(&b).is_empty());
        let mut c = Canvas::new(2, 2);
        c.copy_from(&a);
        assert_eq!((c.w, c.h), (5, 5));
        assert!(c.is_near(2, 3));
        assert!(a.diff(&c).is_empty());
    }

    #[test]
    fn glow_stays_inside_its_radius_and_brightens_the_centre() {
        let mut c = Canvas::new(21, 21);
        c.glow(10, 10, 5, [255.0; 3], 1.0);
        for y in 0..21 {
            for x in 0..21 {
                let d = f64::from((x - 10) * (x - 10) + (y - 10) * (y - 10)).sqrt();
                if d >= 5.0 {
                    assert_eq!(c.get(x, y), 0, "{x},{y}");
                }
            }
        }
        assert_eq!(c.get(10, 10), 0xcccccc);
        // Off-canvas, zero and absurd radii are harmless.
        c.glow(-50, -50, 5, RED, 1.0);
        c.glow(3, 3, 0, RED, 1.0);
        c.glow(3, 3, -4, RED, 1.0);
        c.glow(i32::MAX, i32::MIN, i32::MAX, RED, 1.0);
    }

    #[test]
    fn hostile_line_and_poly_inputs_return_quickly() {
        let t = Instant::now();
        let mut n = 0u64;
        let bad = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 1e18];
        for &v in &bad {
            line(0.0, 0.0, v, v, 3, |_, _, _| n += 1);
            line(v, 0.0, 5.0, 5.0, 1_000_000, |_, _, _| n += 1);
            line(0.0, 0.0, 5.0, 5.0, i32::MAX, |_, _, _| n += 1);
            poly(&[(0.0, 0.0), (v, 0.0), (0.0, 5.0)], |_, _| n += 1);
            poly(&[(0.0, 0.0), (v, v), (v, -v), (0.0, 5.0)], |_, _| n += 1);
        }
        poly(&[(-1e9, -1e9), (1e9, -1e9), (1e9, 1e9), (-1e9, 1e9)], |_, _| n += 1);
        poly(&[], |_, _| n += 1);
        poly(&[(1.0, 1.0)], |_, _| n += 1);
        assert!(n < 200_000_000, "{n}");
        assert!(t.elapsed().as_secs_f64() < 10.0, "took {:?}", t.elapsed());
    }

    #[test]
    fn horizontal_line_of_width_three_covers_the_expected_cells() {
        let mut got = vec![];
        line(2.0, 5.0, 6.0, 5.0, 3, |x, y, k| got.push((x, y, k)));
        let cells: std::collections::BTreeSet<(i32, i32)> = got.iter().map(|&(x, y, _)| (x, y)).collect();
        let want: std::collections::BTreeSet<(i32, i32)> = (1..=7).map(|x| (x, 5)).collect();
        assert_eq!(cells, want);
        assert_eq!(got.len(), 15);
        assert!(got.iter().all(|g| g.2 == 0.0 || g.2 == 0.5 || g.2 == 1.0));
        let mut one = vec![];
        line(3.0, 3.0, 3.0, 3.0, 1, |x, y, k| one.push((x, y, k)));
        assert_eq!(one, vec![(3, 3, 0.0), (3, 3, 0.0)]);
    }

    #[test]
    fn poly_fills_a_rectangle_with_the_mockup_rule() {
        let mut got = std::collections::BTreeSet::new();
        poly(&[(2.0, 2.0), (6.0, 2.0), (6.0, 5.0), (2.0, 5.0)], |x, y| {
            assert!(got.insert((x, y)), "twice {x},{y}");
        });
        let want: std::collections::BTreeSet<(i32, i32)> =
            (2..5).flat_map(|y| (2..6).map(move |x| (x, y))).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn empty_canvas_is_a_no_op() {
        for (w, h) in [(0, 5), (5, 0), (-3, 4), (4, -1)] {
            let mut c = Canvas::new(w, h);
            assert_eq!((c.w, c.h), (0, 0));
            c.put(0, 0, RED);
            c.put_near(0, 0, RED);
            c.put_far(0, 0, RED);
            c.blend(0, 0, RED, 1.0);
            c.blend_far(0, 0, RED, 1.0);
            c.glow(0, 0, 3, RED, 1.0);
            assert_eq!(c.get(0, 0), 0);
            assert!(!c.is_near(0, 0));
            assert!(c.diff(&Canvas::new(0, 0)).is_empty());
            assert!(c.diff(&Canvas::new(0, 0)).is_empty());
            let mut fb = Framebuffer::new(10, 10);
            c.upscale(RectPx::new(0, 0, 5, 5), 6, &mut fb);
            assert!(fb.px.iter().all(|&p| p == 0));
        }
    }

    #[test]
    fn out_of_bounds_access_is_safe() {
        let mut c = Canvas::new(3, 3);
        c.put(-1, 0, RED);
        c.put(3, 0, RED);
        c.put(0, 3, RED);
        c.put(i32::MIN, i32::MAX, RED);
        assert_eq!(c.get(-1, 0), 0);
        assert!(!c.is_near(9, 9));
        assert!(c.px.iter().all(|&p| p == 0));
    }

    /// Frame budget: an unchanged 573x240 canvas plus a 10% upscale at art 6.
    #[test]
    #[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
    fn diff_and_partial_upscale_take_under_two_ms() {
        let mut a = Canvas::new(573, 240);
        fill_pattern(&mut a);
        let b = a.clone();
        let mut fb = Framebuffer::new(573 * 6, 240 * 6);
        let r = RectPx::new(40, 20, 181, 76); // ~10% of the canvas
        let mut best = f64::MAX;
        for _ in 0..20 {
            let t = Instant::now();
            let d = a.diff(&b);
            a.upscale(r, 6, &mut fb);
            best = best.min(t.elapsed().as_secs_f64() * 1000.0);
            assert!(d.is_empty());
        }
        println!("diff + 10% upscale: {best:.3} ms (best of 20)");
        assert!(best < 2.0, "{best} ms");
    }
}
