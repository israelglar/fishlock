use crate::config::{Config, ScreenCfg};
use crate::geom::{RectMm, RectPx};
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
}

impl Screen {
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
}

fn mm_per_px(m: &MonitorInfo) -> f64 {
    let ax = |mm: f64, px: i32| if mm > 0.0 && px > 0 { Some(mm / px as f64) } else { None };
    match (ax(m.w_mm, m.w_px), ax(m.h_mm, m.h_px)) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => 0.25,
    }
}

fn size_or(mm: f64, px: i32, scale: f64) -> f64 {
    if mm > 0.0 { mm } else { px as f64 * scale }
}

/// Index into `cfg.screen` per monitor (monitors sorted left-to-right).
fn assign_idx(ms: &[MonitorInfo], cfg: &Config) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; ms.len()];
    let mut keys: Vec<&str> = Vec::new();
    for m in ms {
        if let Some(k) = m.edid.as_deref() {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    for key in keys {
        let idx: Vec<usize> = (0..ms.len()).filter(|&i| ms[i].edid.as_deref() == Some(key)).collect();
        let entries: Vec<usize> = (0..cfg.screen.len()).filter(|&e| cfg.screen[e].matcher.edid == key).collect();
        let mut free = idx.clone();
        for &e in entries.iter().filter(|&&e| cfg.screen[e].matcher.x_order.is_some()) {
            if let Some(&i) = idx.get(cfg.screen[e].matcher.x_order.unwrap()) {
                if out[i].is_none() {
                    out[i] = Some(e);
                    free.retain(|&f| f != i);
                }
            }
        }
        let mut rest = free.into_iter();
        for &e in entries.iter().filter(|&&e| cfg.screen[e].matcher.x_order.is_none()) {
            if let Some(i) = rest.next() {
                out[i] = Some(e);
            }
        }
    }
    out
}

/// Config entry per monitor (monitors sorted left-to-right).
fn assign<'a>(ms: &[MonitorInfo], cfg: &'a Config) -> Vec<Option<&'a ScreenCfg>> {
    assign_idx(ms, cfg).into_iter().map(|o| o.map(|e| &cfg.screen[e])).collect()
}

/// Human-readable problems with how `cfg` maps onto the live monitors.
pub fn layout_warnings(monitors: &[MonitorInfo], cfg: &Config) -> Vec<String> {
    let mut ms = monitors.to_vec();
    ms.sort_by_key(|m| (m.x, m.y));
    let assigned = assign_idx(&ms, cfg);
    let mut out = Vec::new();
    if !cfg.screen.is_empty() {
        for (m, a) in ms.iter().zip(&assigned) {
            if a.is_none() {
                out.push(format!(
                    "monitor at +{}+{} (EDID {}) has no layout entry; using fallback position (it will not line up with configured screens)",
                    m.x,
                    m.y,
                    m.edid.as_deref().unwrap_or("none")
                ));
            }
        }
    }
    for (e, c) in cfg.screen.iter().enumerate() {
        if assigned.contains(&Some(e)) {
            continue;
        }
        let n = e + 1;
        let key = c.matcher.edid.as_str();
        let connected = ms.iter().filter(|m| m.edid.as_deref() == Some(key)).count();
        if connected == 0 {
            out.push(format!("layout entry #{n}: no connected monitor has EDID {key} (undocked?)"));
            continue;
        }
        match c.matcher.x_order {
            Some(k) if k >= connected => out.push(format!(
                "layout entry #{n}: x_order {k} but only {connected} connected monitor(s) have EDID {key}"
            )),
            Some(k) => {
                let j = assigned.iter().flatten().copied().find(|&j| {
                    cfg.screen[j].matcher.edid == key && cfg.screen[j].matcher.x_order == Some(k)
                });
                match j {
                    Some(j) => out.push(format!("layout entry #{n}: x_order {k} already used by entry #{}", j + 1)),
                    None => out.push(format!("layout entry #{n} (edid {key}, x_order {k}) matched no monitor")),
                }
            }
            None => out.push(format!(
                "layout entry #{n}: more entries without x_order than connected monitors with EDID {key}"
            )),
        }
    }
    out
}

impl World {
    pub fn build(monitors: &[MonitorInfo], cfg: &Config) -> World {
        let mut ms = monitors.to_vec();
        ms.sort_by_key(|m| (m.x, m.y));
        let assigned = assign(&ms, cfg);
        // One shared fallback scale: the lowest DPI, so fallback screens never overlap.
        let scale = ms.iter().map(mm_per_px).fold(0.0, f64::max);
        let screens: Vec<Screen> = ms
            .iter()
            .zip(assigned)
            .map(|(m, c)| {
                let px = RectPx::new(m.x, m.y, m.w_px, m.h_px);
                let size = [size_or(m.w_mm, m.w_px, scale), size_or(m.h_mm, m.h_px, scale)];
                match c {
                    Some(c) => {
                        let [w, h] = c.size_mm.unwrap_or(size);
                        let visible = RectMm { x: c.origin_mm[0], y: c.origin_mm[1], w, h };
                        let [l, r, t, b] = c.bezel_mm;
                        Screen { px, visible, outer: visible.grow(l, r, t, b) }
                    }
                    None => {
                        let visible =
                            RectMm { x: m.x as f64 * scale, y: m.y as f64 * scale, w: size[0], h: size[1] };
                        Screen { px, visible, outer: visible }
                    }
                }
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
        World { screens, surface, x_min, x_max }
    }

    /// Screen with the lowest outer bottom among those whose outer rect spans x.
    fn defining(&self, x: f64) -> Option<&Screen> {
        let mut best: Option<&Screen> = None;
        for s in self.screens.iter().filter(|s| s.outer.contains_x(x)) {
            match best {
                Some(b) if b.outer.bottom() > s.outer.bottom() => {}
                Some(b)
                    if b.outer.bottom() == s.outer.bottom()
                        && (b.visible.contains_x(x) || !s.visible.contains_x(x)) => {}
                _ => best = Some(s),
            }
        }
        best
    }

    fn clamp_x(&self, x: f64) -> f64 {
        if self.x_max <= self.x_min {
            return self.x_min;
        }
        x.clamp(self.x_min, self.x_max - 1e-9)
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
        let cfg = Config::parse(
            r#"
            [[screen]]
            match = { edid = "EXT-2700-00000001", x_order = 1 }
            origin_mm = [0, 0]
            [[screen]]
            match = { edid = "EXT-2700-00000001", x_order = 0 }
            origin_mm = [613, 0]
            "#,
        )
        .unwrap();
        let w = World::build(&fixtures::docked(), &cfg);
        assert_eq!(w.screens[0].visible.x, 613.0); // leftmost in X got x_order 0
        assert_eq!(w.screens[1].visible.x, 0.0);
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
            "#,
        )
        .unwrap();
        let w = World::build(&fixtures::docked(), &cfg);
        assert_eq!(w.screens[0].visible.x, 0.0);
        assert_eq!(w.screens[1].visible.x, 613.0);
    }

    #[test]
    fn mobile_fallback_uses_edid_size() {
        let w = World::build(&fixtures::mobile(), &Config::default());
        assert_eq!(w.screens.len(), 1);
        assert_eq!(w.screens[0].visible, RectMm { x: 0.0, y: 0.0, w: 344.0, h: 215.0 });
        assert_eq!(w.screens[0].outer, w.screens[0].visible);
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
        assert!((w.water_area_mm2() - 344.0 * 190.0).abs() < 400.0);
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
    fn warnings_none_when_everything_matches() {
        assert!(layout_warnings(&fixtures::docked(), &fixtures::docked_config()).is_empty());
        assert!(layout_warnings(&fixtures::docked(), &Config::default()).is_empty());
    }

    #[test]
    fn warns_about_monitor_without_entry() {
        let cfg = Config::parse(
            r#"
[[screen]]
match = { edid = "EXT-2700-00000001", x_order = 0 }
origin_mm = [0, 0]
[[screen]]
match = { edid = "EXT-2700-00000001", x_order = 1 }
origin_mm = [613, 0]
"#,
        )
        .unwrap();
        let w = layout_warnings(&fixtures::docked(), &cfg);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("+2560+1440") && w[0].contains("LAP-0001-00000000") && w[0].contains("no layout entry"));
    }

    #[test]
    fn warns_about_duplicate_x_order() {
        let cfg = Config::parse(
            r#"
[[screen]]
match = { edid = "EXT-2700-00000001", x_order = 0 }
origin_mm = [0, 0]
[[screen]]
match = { edid = "EXT-2700-00000001", x_order = 0 }
origin_mm = [613, 0]
[[screen]]
match = { edid = "LAP-0001-00000000" }
origin_mm = [740, 460]
"#,
        )
        .unwrap();
        let w = layout_warnings(&fixtures::docked(), &cfg);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w.iter().any(|s| s.contains("entry #2: x_order 0 already used by entry #1")), "{w:?}");
        assert!(w.iter().any(|s| s.contains("monitor at +2560+0") && s.contains("no layout entry")), "{w:?}");
    }

    #[test]
    fn warns_about_unknown_edid() {
        let cfg = Config::parse(
            r#"
[[screen]]
match = { edid = "NOP-0000-00000000" }
origin_mm = [0, 0]
"#,
        )
        .unwrap();
        let w = layout_warnings(&fixtures::mobile(), &cfg);
        assert!(w.iter().any(|s| s.contains("entry #1: no connected monitor has EDID NOP-0000-00000000 (undocked?)")), "{w:?}");
    }

    #[test]
    fn warns_about_out_of_range_x_order() {
        let cfg = Config::parse(
            r#"
[[screen]]
match = { edid = "EXT-2700-00000001", x_order = 5 }
origin_mm = [0, 0]
"#,
        )
        .unwrap();
        let w = layout_warnings(&fixtures::docked(), &cfg);
        assert!(
            w.iter().any(|s| s.contains("entry #1: x_order 5 but only 2 connected monitor(s) have EDID EXT-2700-00000001")),
            "{w:?}"
        );
    }
}
