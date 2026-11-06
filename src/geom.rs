use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct V2 {
    pub x: f64,
    pub y: f64,
}

impl V2 {
    pub const ZERO: V2 = V2 { x: 0.0, y: 0.0 };
    pub fn new(x: f64, y: f64) -> V2 {
        V2 { x, y }
    }
    pub fn len(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2::new(self.x + o.x, self.y + o.y)
    }
}

impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 {
        V2::new(self.x * k, self.y * k)
    }
}

/// Rectangle in millimetres, y grows downward.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectMm {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl RectMm {
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    /// Half-open: [x, right).
    pub fn contains_x(&self, x: f64) -> bool {
        x >= self.x && x < self.right()
    }
    pub fn grow(&self, l: f64, r: f64, t: f64, b: f64) -> RectMm {
        RectMm { x: self.x - l, y: self.y - t, w: self.w + l + r, h: self.h + t + b }
    }
}

/// Rectangle in device pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectPx {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectPx {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> RectPx {
        RectPx { x, y, w, h }
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn is_empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
    pub fn area(&self) -> i64 {
        if self.is_empty() { 0 } else { self.w as i64 * self.h as i64 }
    }
    pub fn intersect(&self, o: &RectPx) -> Option<RectPx> {
        let x = self.x.max(o.x);
        let y = self.y.max(o.y);
        let r = self.right().min(o.right());
        let b = self.bottom().min(o.bottom());
        if r > x && b > y { Some(RectPx::new(x, y, r - x, b - y)) } else { None }
    }
    pub fn union(&self, o: &RectPx) -> RectPx {
        let x = self.x.min(o.x);
        let y = self.y.min(o.y);
        let r = self.right().max(o.right());
        let b = self.bottom().max(o.bottom());
        RectPx::new(x, y, r - x, b - y)
    }
    /// Overlapping or sharing an edge.
    pub fn touches(&self, o: &RectPx) -> bool {
        self.x <= o.right() && o.x <= self.right() && self.y <= o.bottom() && o.y <= self.bottom()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_px_intersect_and_union() {
        let a = RectPx::new(0, 0, 10, 10);
        let b = RectPx::new(5, 5, 10, 10);
        assert_eq!(a.intersect(&b), Some(RectPx::new(5, 5, 5, 5)));
        assert_eq!(a.union(&b), RectPx::new(0, 0, 15, 15));
        assert_eq!(a.intersect(&RectPx::new(10, 0, 5, 5)), None);
        assert!(a.touches(&RectPx::new(10, 0, 5, 5)));
        assert!(!a.touches(&RectPx::new(11, 0, 5, 5)));
    }

    #[test]
    fn rect_mm_grow_and_contains() {
        let r = RectMm { x: 10.0, y: 0.0, w: 100.0, h: 50.0 }.grow(1.0, 2.0, 3.0, 4.0);
        assert_eq!(r, RectMm { x: 9.0, y: -3.0, w: 103.0, h: 57.0 });
        assert!(r.contains_x(9.0));
        assert!(!r.contains_x(112.0));
    }
}
