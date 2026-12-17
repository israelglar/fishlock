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

/// Some rect contains the point (half-open rects): what "a screen shows this point" means.
pub fn any_contains(rects: &[RectMm], p: V2) -> bool {
    rects.iter().any(|r| r.contains(p))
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
    /// Half-open: [x, right) x [y, bottom).
    pub fn contains(&self, p: V2) -> bool {
        self.contains_x(p.x) && p.y >= self.y && p.y < self.bottom()
    }
    /// The part inside both, clamped to zero width and/or height where they do not meet.
    pub fn clip(&self, o: &RectMm) -> RectMm {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        RectMm { x, y, w: (self.right().min(o.right()) - x).max(0.0), h: (self.bottom().min(o.bottom()) - y).max(0.0) }
    }
    /// The part inside both, if it has any area.
    pub fn intersect(&self, o: &RectMm) -> Option<RectMm> {
        let r = self.clip(o);
        (r.w > 0.0 && r.h > 0.0).then_some(r)
    }
    /// The smallest rect holding both.
    pub fn union(&self, o: &RectMm) -> RectMm {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        RectMm { x, y, w: self.right().max(o.right()) - x, h: self.bottom().max(o.bottom()) - y }
    }
    /// The smallest rect holding all of `rects`; None for none.
    pub fn hull(rects: impl Iterator<Item = RectMm>) -> Option<RectMm> {
        rects.reduce(|a, b| a.union(&b))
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
    fn rect_mm_contains_clip_intersect_union() {
        let a = RectMm { x: 0.0, y: 0.0, w: 10.0, h: 10.0 };
        let b = RectMm { x: 5.0, y: 8.0, w: 10.0, h: 10.0 };
        assert!(a.contains(V2::new(0.0, 0.0)) && !a.contains(V2::new(10.0, 5.0)) && !a.contains(V2::new(5.0, 10.0)));
        assert_eq!(a.intersect(&b), Some(RectMm { x: 5.0, y: 8.0, w: 5.0, h: 2.0 }));
        assert_eq!(a.union(&b), RectMm { x: 0.0, y: 0.0, w: 15.0, h: 18.0 });
        // Side by side (shared edge): no area, and clip keeps the zero.
        let c = RectMm { x: 10.0, y: 2.0, w: 4.0, h: 4.0 };
        assert_eq!(a.intersect(&c), None);
        assert_eq!(a.clip(&c), RectMm { x: 10.0, y: 2.0, w: 0.0, h: 4.0 });
    }

    #[test]
    fn rect_mm_grow_and_contains() {
        let r = RectMm { x: 10.0, y: 0.0, w: 100.0, h: 50.0 }.grow(1.0, 2.0, 3.0, 4.0);
        assert_eq!(r, RectMm { x: 9.0, y: -3.0, w: 103.0, h: 57.0 });
        assert!(r.contains_x(9.0));
        assert!(!r.contains_x(112.0));
    }
}
