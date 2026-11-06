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
    if m.w_mm > 0.0 && m.w_px > 0 { m.w_mm / m.w_px as f64 } else { 0.25 }
}

fn size_or(mm: f64, px: i32, scale: f64) -> f64 {
    if mm > 0.0 { mm } else { px as f64 * scale }
}

/// Config entry per monitor (monitors sorted left-to-right).
fn assign<'a>(ms: &[MonitorInfo], cfg: &'a Config) -> Vec<Option<&'a ScreenCfg>> {
    let mut out: Vec<Option<&ScreenCfg>> = vec![None; ms.len()];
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
        let entries: Vec<&ScreenCfg> = cfg.screen.iter().filter(|c| c.matcher.edid == key).collect();
        let mut free = idx.clone();
        for e in entries.iter().filter(|e| e.matcher.x_order.is_some()) {
            if let Some(&i) = idx.get(e.matcher.x_order.unwrap()) {
                if out[i].is_none() {
                    out[i] = Some(*e);
                    free.retain(|&f| f != i);
                }
            }
        }
        let mut rest = free.into_iter();
        for e in entries.iter().filter(|e| e.matcher.x_order.is_none()) {
            if let Some(i) = rest.next() {
                out[i] = Some(*e);
            }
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
        let surface = screens.iter().map(|s| s.outer.y).fold(f64::INFINITY, f64::min);
        let x_min = screens.iter().map(|s| s.outer.x).fold(f64::INFINITY, f64::min);
        let x_max = screens.iter().map(|s| s.outer.right()).fold(f64::NEG_INFINITY, f64::max);
        World { screens, surface, x_min, x_max }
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
}
