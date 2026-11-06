use crate::geom::RectPx;

/// XRGB pixels, 0x00RRGGBB, row-major.
#[derive(Clone, PartialEq)]
pub struct Framebuffer {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl std::fmt::Debug for Framebuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Framebuffer({}x{})", self.w, self.h)
    }
}

impl Framebuffer {
    pub fn new(w: i32, h: i32) -> Framebuffer {
        Framebuffer { w, h, px: vec![0; (w.max(0) * h.max(0)) as usize] }
    }
    pub fn bounds(&self) -> RectPx {
        RectPx::new(0, 0, self.w, self.h)
    }
    pub fn get(&self, x: i32, y: i32) -> u32 {
        debug_assert!(x >= 0 && y >= 0 && x < self.w && y < self.h);
        self.px[(y * self.w + x) as usize]
    }
    pub fn fill_rect(&mut self, r: RectPx, c: u32) {
        let Some(r) = r.intersect(&self.bounds()) else { return };
        for y in r.y..r.bottom() {
            let row = (y * self.w) as usize;
            self.px[row + r.x as usize..row + r.right() as usize].fill(c);
        }
    }
    /// Copy `r` from a framebuffer of the same size.
    pub fn copy_rect_from(&mut self, src: &Framebuffer, r: RectPx) {
        assert_eq!((self.w, self.h), (src.w, src.h));
        let Some(r) = r.intersect(&self.bounds()) else { return };
        for y in r.y..r.bottom() {
            let a = (y * self.w + r.x) as usize;
            let b = a + r.w as usize;
            self.px[a..b].copy_from_slice(&src.px[a..b]);
        }
    }
    pub fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for p in &self.px {
            h ^= *p as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_is_clipped() {
        let mut fb = Framebuffer::new(4, 4);
        fb.fill_rect(RectPx::new(2, 2, 10, 10), 7);
        assert_eq!(fb.get(3, 3), 7);
        assert_eq!(fb.get(1, 1), 0);
    }
}
