use crate::geom::RectPx;

/// Above this share of the screen, push the whole frame instead.
pub const FULL_FRAME_RATIO: f64 = 0.4;

pub fn merge(mut rects: Vec<RectPx>) -> Vec<RectPx> {
    rects.retain(|r| !r.is_empty());
    loop {
        let mut merged = false;
        'outer: for i in 0..rects.len() {
            for j in (i + 1)..rects.len() {
                if rects[i].touches(&rects[j]) {
                    rects[i] = rects[i].union(&rects[j]);
                    rects.swap_remove(j);
                    merged = true;
                    break 'outer;
                }
            }
        }
        if !merged {
            return rects;
        }
    }
}

pub fn finalize(rects: Vec<RectPx>, bounds: RectPx) -> Vec<RectPx> {
    let clipped: Vec<RectPx> = rects.iter().filter_map(|r| r.intersect(&bounds)).collect();
    let merged = merge(clipped);
    let area: i64 = merged.iter().map(|r| r.area()).sum();
    if area as f64 > FULL_FRAME_RATIO * bounds.area() as f64 { vec![bounds] } else { merged }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_touching_keeps_separate() {
        let out = merge(vec![RectPx::new(0, 0, 10, 10), RectPx::new(10, 0, 5, 5), RectPx::new(50, 50, 2, 2)]);
        assert_eq!(out.len(), 2);
        assert!(out.contains(&RectPx::new(0, 0, 15, 10)));
    }

    #[test]
    fn large_damage_becomes_full_frame() {
        let b = RectPx::new(0, 0, 100, 100);
        assert_eq!(finalize(vec![RectPx::new(0, 0, 100, 50)], b), vec![b]);
        assert_eq!(finalize(vec![RectPx::new(-5, -5, 10, 10)], b), vec![RectPx::new(0, 0, 5, 5)]);
    }
}
