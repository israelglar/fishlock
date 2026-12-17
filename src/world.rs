use crate::config::Config;
use crate::geom::{RectMm, RectPx};
use crate::layout::{self, Source};
use crate::monitors::MonitorInfo;

/// Height of the visible ground strip above a screen's visible bottom edge.
pub const GROUND_MM: f64 = 25.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Root-window pixel rect.
    pub px: RectPx,
    /// Visible area in tank mm.
    pub visible: RectMm,
    /// Visible area grown by bezels.
    pub outer: RectMm,
    /// Shows the same pixels as another screen, so it adds nothing to the tank.
    pub mirror: bool,
}

/// One art pixel in mm: the unit the sprites and the mockup's lengths are drawn in.
pub const ART_MM: f64 = 1.5;

/// Device pixels per art pixel on a screen of `ppm` pixels per mm: a whole number, so art pixels
/// stay square and uniform. The renderer draws with it and the scene places by it.
pub fn art_px(ppm: f64) -> i32 {
    (ART_MM * ppm).round().max(1.0) as i32
}

/// Index of the screen that owns the floor at `x`, from `(outer, visible)` rects: the lowest outer
/// bottom among those whose outer rect spans `x`. On a tie the earlier one stays, unless it does
/// not show the column and the later one does. `World` and `Terrain` both use this one rule.
pub fn floor_owner(screens: impl Iterator<Item = (RectMm, RectMm)>, x: f64) -> Option<usize> {
    let mut best: Option<(usize, RectMm, RectMm)> = None;
    for (i, (outer, visible)) in screens.enumerate() {
        if !outer.contains_x(x) {
            continue;
        }
        match best {
            Some((_, bo, _)) if bo.bottom() > outer.bottom() => {}
            Some((_, bo, bv)) if bo.bottom() == outer.bottom() && (bv.contains_x(x) || !visible.contains_x(x)) => {}
            _ => best = Some((i, outer, visible)),
        }
    }
    best.map(|b| b.0)
}

impl Screen {
    /// How much bigger than its mm footprint a sprite is drawn on this screen: the art pixel,
    /// rounded to whole device pixels, in units of 1.5 mm; never below 1, because a smaller art
    /// pixel only draws the sprite smaller than the room reserved for it.
    pub fn art_scale(&self) -> f64 {
        let ppm = f64::from(self.px.w) / self.visible.w;
        if !(ppm.is_finite() && ppm > 0.0) {
            return 1.0;
        }
        (f64::from(art_px(ppm)) / (ART_MM * ppm)).max(1.0)
    }

    pub fn bezel_bottom(&self) -> f64 {
        self.outer.bottom() - self.visible.bottom()
    }
}

/// The physical tank. Screens are sorted by root (x, y), same order as sorted monitors.
#[derive(Clone, Debug, PartialEq)]
pub struct World {
    pub screens: Vec<Screen>,
    pub surface: f64,
    pub x_min: f64,
    pub x_max: f64,
    /// How the screens were placed.
    pub source: Source,
}

impl World {
    /// Placement is `layout::place` (a matching profile, else automatic), so the world never
    /// mixes configured and unconfigured screens.
    pub fn build(monitors: &[MonitorInfo], cfg: &Config) -> World {
        let mut ms = monitors.to_vec();
        ms.sort_by_key(|m| (m.x, m.y));
        let placement = layout::place(&ms, cfg);
        let screens: Vec<Screen> = ms
            .iter()
            .zip(&placement.screens)
            .map(|(m, p)| Screen {
                px: RectPx::new(m.x, m.y, m.w_px, m.h_px),
                visible: p.visible,
                outer: p.outer(),
                mirror: p.mirror,
            })
            .collect();
        let (surface, x_min, x_max) = if screens.is_empty() {
            (0.0, 0.0, 0.0)
        } else {
            (
                screens.iter().map(|s| s.outer.y).fold(f64::INFINITY, f64::min),
                screens.iter().map(|s| s.outer.x).fold(f64::INFINITY, f64::min),
                screens.iter().map(|s| s.outer.right()).fold(f64::NEG_INFINITY, f64::max),
            )
        };
        World { screens, surface, x_min, x_max, source: placement.source }
    }

    /// Screen with the lowest outer bottom among those whose outer rect spans x.
    fn defining(&self, x: f64) -> Option<&Screen> {
        floor_owner(self.screens.iter().map(|s| (s.outer, s.visible)), x).map(|i| &self.screens[i])
    }

    fn clamp_x(&self, x: f64) -> f64 {
        let hi = (self.x_max - 1e-9).max(self.x_min);
        x.clamp(self.x_min, hi)
    }

    /// Height field of the tank bottom (outer rects), interpolated across horizontal gaps.
    pub fn seabed(&self, x: f64) -> f64 {
        if self.screens.is_empty() {
            return self.surface;
        }
        let x = self.clamp_x(x);
        if let Some(s) = self.defining(x) {
            return s.outer.bottom();
        }
        let left = self.screens.iter().map(|s| s.outer.right()).filter(|&r| r <= x).fold(f64::NEG_INFINITY, f64::max);
        let right = self.screens.iter().map(|s| s.outer.x).filter(|&l| l > x).fold(f64::INFINITY, f64::min);
        if !left.is_finite() || !right.is_finite() {
            let edge = if left.is_finite() { left - 1e-6 } else { right };
            if !edge.is_finite() {
                return self.surface;
            }
            return self.defining(edge).map_or(self.surface, |s| s.outer.bottom());
        }
        let lv = self.defining(left - 1e-6).map_or(self.surface, |s| s.outer.bottom());
        let rv = self.defining(right).map_or(self.surface, |s| s.outer.bottom());
        lv + (rv - lv) * (x - left) / (right - left)
    }

    /// The single solid boundary: water is y < floor(x). Used by sim and renderers.
    pub fn floor(&self, x: f64) -> f64 {
        let x = self.clamp_x(x);
        match self.defining(x) {
            Some(s) if s.visible.contains_x(x) => s.outer.bottom() - (s.bezel_bottom() + GROUND_MM),
            _ => self.seabed(x),
        }
    }

    /// Some screen shows this column.
    pub fn shown(&self, x: f64) -> bool {
        self.screens.iter().any(|s| s.visible.contains_x(x))
    }

    pub fn water_area_mm2(&self) -> f64 {
        let mut a = 0.0;
        let mut x = self.x_min + 0.5;
        while x < self.x_max {
            a += (self.floor(x) - self.surface).max(0.0);
            x += 1.0;
        }
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::fixtures;
    use crate::geom::RectMm;
    use crate::monitors::MonitorInfo;

    fn docked() -> World {
        World::build(&fixtures::docked(), &fixtures::docked_config())
    }

    #[test]
    fn docked_screens_in_mm() {
        let w = docked();
        assert_eq!(w.screens[0].visible, RectMm { x: 0.0, y: 0.0, w: 597.0, h: 336.0 });
        assert_eq!(w.screens[0].outer, RectMm { x: -8.0, y: -8.0, w: 613.0, h: 364.0 });
        assert_eq!(w.screens[1].visible.x, 613.0);
        assert_eq!(w.screens[2].visible, RectMm { x: 740.0, y: 460.0, w: 344.0, h: 215.0 });
        assert_eq!(w.screens[2].outer.bottom(), 690.0);
        assert_eq!(w.surface, -8.0);
        assert_eq!(w.x_min, -8.0);
        assert_eq!(w.x_max, 1218.0);
    }

    #[test]
    fn x_order_breaks_identical_edid_tie() {
        // Complete profile; the sizes differ so we can tell which entry each monitor got.
        let cfg = Config::parse(
            r#"
            [[screen]]
            match = { edid = "EXT-2700-00000001", x_order = 1 }
            origin_mm = [613, 0]
            size_mm = [500, 336]
            [[screen]]
            match = { edid = "EXT-2700-00000001", x_order = 0 }
            origin_mm = [0, 0]
            size_mm = [597, 336]
            [[screen]]
            match = { edid = "LAP-0001-00000000" }
            origin_mm = [740, 460]
            "#,
        )
        .unwrap();
        let w = World::build(&fixtures::docked(), &cfg);
        assert_eq!(w.source, Source::Profile("default".into()));
        assert_eq!(w.screens[0].visible.w, 597.0); // leftmost in X got x_order 0
        assert_eq!(w.screens[1].visible.w, 500.0);
    }

    #[test]
    fn identical_edids_without_x_order_go_left_to_right() {
        let cfg = Config::parse(
            r#"
            [[screen]]
            match = { edid = "EXT-2700-00000001" }
            origin_mm = [0, 0]
            [[screen]]
            match = { edid = "EXT-2700-00000001" }
            origin_mm = [613, 0]
            [[screen]]
            match = { edid = "LAP-0001-00000000" }
            origin_mm = [740, 460]
            "#,
        )
        .unwrap();
        let w = World::build(&fixtures::docked(), &cfg);
        assert_eq!(w.screens[0].visible.x, 0.0);
        assert_eq!(w.screens[1].visible.x, 613.0);
    }

    #[test]
    fn config_missing_a_monitor_is_not_used() {
        // The laptop has no entry: the whole profile is refused, nothing is mixed in.
        let cfg = Config::parse(
            r#"
            [[screen]]
            match = { edid = "EXT-2700-00000001", x_order = 0 }
            origin_mm = [1000, 1000]
            [[screen]]
            match = { edid = "EXT-2700-00000001", x_order = 1 }
            origin_mm = [1613, 1000]
            "#,
        )
        .unwrap();
        let w = World::build(&fixtures::docked(), &cfg);
        assert_eq!(w.source, Source::Auto);
        assert_eq!(w.screens[0].visible.x, 0.0);
    }

    #[test]
    fn mirror_is_flagged_and_changes_nothing_else() {
        let mut ms = fixtures::docked();
        let plain = World::build(&ms, &Config::default());
        ms.push(MonitorInfo { edid: None, ..ms[0].clone() });
        let w = World::build(&ms, &Config::default());
        assert_eq!(w.screens.iter().filter(|s| s.mirror).count(), 1);
        assert!(plain.screens.iter().all(|s| !s.mirror));
        let (a, b) = (crate::sim::new_scene(&plain, 5, 0), crate::sim::new_scene(&w, 5, 0));
        assert_eq!(a.plants.len(), b.plants.len());
    }

    #[test]
    fn mobile_fallback_uses_edid_size() {
        let w = World::build(&fixtures::mobile(), &Config::default());
        assert_eq!(w.screens.len(), 1);
        assert_eq!(w.source, Source::Auto);
        assert_eq!(w.screens[0].visible, RectMm { x: 0.0, y: 0.0, w: 344.0, h: 215.0 });
        // Automatic placement assumes an 8 mm bezel all round.
        assert_eq!(w.screens[0].outer, RectMm { x: -8.0, y: -8.0, w: 360.0, h: 231.0 });
    }

    #[test]
    fn fallback_scale_never_overlaps() {
        // High-DPI laptop on the LEFT of a low-DPI external.
        let ms = vec![
            MonitorInfo { x: 0, y: 0, w_px: 2560, h_px: 1600, w_mm: 344.0, h_mm: 215.0, edid: None },
            MonitorInfo { x: 2560, y: 0, w_px: 2560, h_px: 1440, w_mm: 597.0, h_mm: 336.0, edid: None },
        ];
        let w = World::build(&ms, &Config::default());
        assert!(w.screens[0].visible.right() <= w.screens[1].visible.x);
    }

    #[test]
    fn build_is_deterministic() {
        assert_eq!(docked(), docked());
    }

    #[test]
    fn docked_floor_profile() {
        let w = docked();
        assert_eq!(w.floor(300.0), 311.0); // left external: 336 - 25
        assert_eq!(w.floor(650.0), 311.0); // right external beside the laptop
        assert_eq!(w.floor(900.0), 650.0); // laptop trench: 675 - 25
        assert_eq!(w.seabed(736.0), 690.0); // laptop side bezel: hidden trough
        assert_eq!(w.floor(736.0), 690.0);
        assert_eq!(w.floor(600.0), 356.0); // right bezel of left external: hidden
    }

    #[test]
    fn seabed_interpolates_across_gaps() {
        let cfg = Config::parse(
            r#"
            [[screen]]
            match = { edid = "A" }
            origin_mm = [0, 0]
            size_mm = [100, 200]
            [[screen]]
            match = { edid = "B" }
            origin_mm = [150, 0]
            size_mm = [100, 300]
            "#,
        )
        .unwrap();
        let mk = |x, e: &str| MonitorInfo { x, y: 0, w_px: 100, h_px: 100, w_mm: 1.0, h_mm: 1.0, edid: Some(e.into()) };
        let w = World::build(&[mk(0, "A"), mk(100, "B")], &cfg);
        assert!((w.seabed(125.0) - 250.0).abs() < 1e-6);
    }

    #[test]
    fn mobile_floor_and_area() {
        let w = World::build(&fixtures::mobile(), &Config::default());
        assert_eq!(w.floor(100.0), 190.0);
        assert!(w.shown(100.0));
        // Shown columns hold water down to 190 mm, the two hidden 8 mm bezel columns down to 223 mm; the surface is -8.
        assert!((w.water_area_mm2() - (344.0 * 198.0 + 16.0 * 231.0)).abs() < 400.0);
    }

    #[test]
    fn empty_world_does_not_panic() {
        let w = World::build(&[], &Config::default());
        assert!(w.screens.is_empty());
        assert!(w.surface.is_finite() && w.x_min.is_finite() && w.x_max.is_finite());
        assert_eq!(w.floor(0.0), 0.0);
        assert_eq!(w.seabed(0.0), 0.0);
        assert!(!w.shown(0.0));
        assert_eq!(w.water_area_mm2(), 0.0);
    }

    #[test]
    fn zero_width_monitor_does_not_panic() {
        let m = MonitorInfo { x: 0, y: 0, w_px: 0, h_px: 0, w_mm: 0.0, h_mm: 0.0, edid: None };
        let w = World::build(&[m], &Config::default());
        assert!(w.floor(0.0).is_finite());
        assert!(w.seabed(5.0).is_finite());
        assert!(w.water_area_mm2().is_finite());
    }

    #[test]
    fn equal_bottom_tie_prefers_visible_screen() {
        let cfg = Config::parse(
            r#"
            [[screen]]
            match = { edid = "A" }
            origin_mm = [0, 0]
            size_mm = [100, 200]
            bezel_mm = [0, 50, 0, 0]
            [[screen]]
            match = { edid = "B" }
            origin_mm = [100, 0]
            size_mm = [100, 200]
            "#,
        )
        .unwrap();
        let mk = |x, e: &str| MonitorInfo { x, y: 0, w_px: 100, h_px: 100, w_mm: 1.0, h_mm: 1.0, edid: Some(e.into()) };
        let w = World::build(&[mk(0, "A"), mk(100, "B")], &cfg);
        // x = 120 is in A's outer (bezel) and B's visible; both bottoms are 200.
        assert_eq!(w.floor(120.0), 175.0);
    }

    #[test]
    fn fallback_scale_uses_both_axes() {
        // Tall-DPI mismatch: height has the coarser scale.
        let m = MonitorInfo { x: 0, y: 0, w_px: 1000, h_px: 1000, w_mm: 100.0, h_mm: 300.0, edid: None };
        let m2 = MonitorInfo { x: 0, y: 1000, w_px: 1000, h_px: 1000, w_mm: 100.0, h_mm: 300.0, edid: None };
        let w = World::build(&[m, m2], &Config::default());
        assert!(w.screens[0].visible.bottom() <= w.screens[1].visible.y);
    }

    #[test]
    fn implausible_edid_tv_shows_water() {
        let tv = MonitorInfo { x: 0, y: 0, w_px: 3840, h_px: 2160, w_mm: 16.0, h_mm: 9.0, edid: None };
        let lap = MonitorInfo { x: 3840, y: 0, w_px: 2560, h_px: 1600, w_mm: 344.0, h_mm: 215.0, edid: None };
        assert!(World::build(std::slice::from_ref(&tv), &Config::default()).water_area_mm2() > 0.0);
        assert!(World::build(&[tv, lap], &Config::default()).water_area_mm2() > 0.0);
    }

    #[test]
    fn tiny_width_world_never_panics() {
        for w in [0.0, 1e-12, 1e-10, 1e-9, 2e-9, 1e-3] {
            let r = RectMm { x: 100.0, y: 0.0, w, h: 50.0 };
            let w = World {
                screens: vec![Screen { px: RectPx::new(0, 0, 10, 10), visible: r, outer: r, mirror: false }],
                surface: 0.0,
                x_min: r.x,
                x_max: r.right(),
                source: Source::Auto,
            };
            assert!(w.floor(100.0).is_finite());
            assert!(w.seabed(1e6).is_finite());
            assert!(w.water_area_mm2().is_finite());
        }
    }

    #[test]
    fn art_scale_is_the_whole_pixel_art_in_units_of_the_nominal_one() {
        let scale = |n: &str| {
            let (m, c) = crate::fixtures::by_name(n).unwrap();
            World::build(&m, &c).screens.iter().map(Screen::art_scale).collect::<Vec<f64>>()
        };
        // Docked: art pixels of 6 and 11 px are 1.40 and 1.48 mm: smaller than 1.5, so scale 1.
        assert_eq!(scale("docked"), vec![1.0, 1.0, 1.0]);
        // 1366 px over 310 mm: 4.406 px/mm, 6.61 -> 7 px, 1.589 mm.
        assert!((scale("lowres")[0] - 7.0 / (1.5 * 1366.0 / 310.0)).abs() < 1e-12);
        // tiny: 320 px over 300 mm: 1.6 -> 2 px = 1.875 mm.
        assert!((scale("tiny")[0] - 1.25).abs() < 1e-12);
        // Broken screens scale by one rather than by infinity or NaN.
        for (w, px) in [(0.0, 100), (f64::NAN, 100), (100.0, 0)] {
            let r = RectMm { x: 0.0, y: 0.0, w, h: 50.0 };
            let s = Screen { px: RectPx::new(0, 0, px, 10), visible: r, outer: r, mirror: false };
            assert_eq!(s.art_scale(), 1.0);
        }
    }
}
