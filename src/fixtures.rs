//! Monitor layouts for tests and `render-png --fixture`.
use crate::config::Config;
use crate::monitors::MonitorInfo;

pub const EXT: &str = "EXT-2700-00000001";
pub const LAP: &str = "LAP-0001-00000000";
pub const WIDE: &str = "WID-3400-00000001";

pub const ALL: [&str; 7] = ["docked", "mobile", "tiny", "wide-right", "wide-left", "row3", "wide-only"];

/// Odd desks the scene tests also run on. Kept apart from `ALL`, which the render fixtures and the
/// snapshots iterate.
pub const EXTRA: [&str; 6] = ["under-seam", "below-one", "stacked", "mirrored", "small", "lowres"];

/// Every world the placement tests run over: `ALL` then `EXTRA`.
pub fn scene_worlds() -> impl Iterator<Item = &'static str> {
    ALL.into_iter().chain(EXTRA)
}

fn mon(x: i32, y: i32, w_px: i32, h_px: i32, w_mm: f64, h_mm: f64, edid: &str) -> MonitorInfo {
    MonitorInfo { x, y, w_px, h_px, w_mm, h_mm, edid: Some(edid.to_string()) }
}

/// The user's docked layout: two identical-EDID externals side by side, laptop below the right one.
pub fn docked() -> Vec<MonitorInfo> {
    vec![
        mon(0, 0, 2560, 1440, 597.0, 336.0, EXT),
        mon(2560, 0, 2560, 1440, 597.0, 336.0, EXT),
        mon(2560, 1440, 2560, 1600, 344.0, 215.0, LAP),
    ]
}

/// Physical layout: externals bezel-to-bezel, laptop centred under the right one, ~10 cm lower.
pub const DOCKED_TOML: &str = r#"
[[screen]]
match = { edid = "EXT-2700-00000001", x_order = 0 }
origin_mm = [0, 0]
bezel_mm = [8, 8, 8, 20]

[[screen]]
match = { edid = "EXT-2700-00000001", x_order = 1 }
origin_mm = [613, 0]
bezel_mm = [8, 8, 8, 20]

[[screen]]
match = { edid = "LAP-0001-00000000" }
origin_mm = [740, 460]
bezel_mm = [6, 6, 6, 15]
"#;

pub fn docked_config() -> Config {
    Config::parse(DOCKED_TOML).expect("fixture config parses")
}

pub fn mobile() -> Vec<MonitorInfo> {
    vec![mon(0, 0, 2560, 1600, 344.0, 215.0, LAP)]
}

/// Small L-shaped layout for fast render tests (unconfigured: exercises the fallback).
pub fn tiny() -> Vec<MonitorInfo> {
    vec![
        mon(0, 0, 320, 180, 300.0, 169.0, "TNY-0001-00000001"),
        mon(320, 0, 320, 180, 300.0, 169.0, "TNY-0001-00000001"),
        mon(320, 180, 320, 200, 172.0, 107.0, "TNY-0002-00000000"),
    ]
}

/// Ultrawide with the laptop to its right, tops aligned.
pub fn wide_right() -> Vec<MonitorInfo> {
    vec![
        mon(0, 0, 3440, 1440, 797.0, 333.0, WIDE),
        mon(3440, 0, 2560, 1600, 344.0, 215.0, LAP),
    ]
}

/// Laptop on the left, ultrawide to its right.
pub fn wide_left() -> Vec<MonitorInfo> {
    vec![
        mon(0, 0, 2560, 1600, 344.0, 215.0, LAP),
        mon(2560, 0, 3440, 1440, 797.0, 333.0, WIDE),
    ]
}

/// Laptop plus two identical externals in one row.
pub fn row3() -> Vec<MonitorInfo> {
    vec![
        mon(0, 0, 2560, 1600, 344.0, 215.0, LAP),
        mon(2560, 0, 2560, 1440, 597.0, 336.0, EXT),
        mon(5120, 0, 2560, 1440, 597.0, 336.0, EXT),
    ]
}

pub fn wide_only() -> Vec<MonitorInfo> {
    vec![mon(0, 0, 3440, 1440, 797.0, 333.0, WIDE)]
}

/// Israel's real desk: two externals side by side, the laptop centred under their seam.
pub fn under_seam() -> Vec<MonitorInfo> {
    vec![
        mon(0, 0, 2560, 1440, 597.0, 336.0, EXT),
        mon(2560, 0, 2560, 1440, 597.0, 336.0, EXT),
        mon(1280, 1440, 2560, 1600, 344.0, 215.0, LAP),
    ]
}

/// One external with the laptop centred under it.
pub fn below_one() -> Vec<MonitorInfo> {
    vec![mon(0, 0, 2560, 1440, 597.0, 336.0, EXT), mon(0, 1440, 2560, 1600, 344.0, 215.0, LAP)]
}

/// Two externals one above the other: only the lower one has floor.
pub fn stacked() -> Vec<MonitorInfo> {
    vec![mon(0, 0, 2560, 1440, 597.0, 336.0, EXT), mon(0, 1440, 2560, 1440, 597.0, 336.0, EXT)]
}

/// Two monitors showing the same X rect (mirrored): one tank, the larger screen.
pub fn mirrored() -> Vec<MonitorInfo> {
    vec![mon(0, 0, 1920, 1080, 597.0, 336.0, EXT), mon(0, 0, 1920, 1080, 344.0, 215.0, LAP)]
}

/// A 120 x 90 mm screen: the smallest tank anyone plausibly has.
pub fn small() -> Vec<MonitorInfo> {
    vec![mon(0, 0, 800, 600, 120.0, 90.0, "SML-0001-00000000")]
}

/// A 1366 x 768 laptop panel, 310 x 174 mm: 4.4 px per mm, so an art pixel is 7 px = 1.59 mm.
pub fn lowres() -> Vec<MonitorInfo> {
    vec![mon(0, 0, 1366, 768, 310.0, 174.0, "LOW-0001-00000000")]
}

pub fn by_name(name: &str) -> Option<(Vec<MonitorInfo>, Config)> {
    match name {
        "docked" => Some((docked(), docked_config())),
        "mobile" => Some((mobile(), Config::default())),
        "tiny" => Some((tiny(), Config::default())),
        "wide-right" => Some((wide_right(), Config::default())),
        "wide-left" => Some((wide_left(), Config::default())),
        "row3" => Some((row3(), Config::default())),
        "wide-only" => Some((wide_only(), Config::default())),
        "under-seam" => Some((under_seam(), Config::default())),
        "below-one" => Some((below_one(), Config::default())),
        "stacked" => Some((stacked(), Config::default())),
        "mirrored" => Some((mirrored(), Config::default())),
        "small" => Some((small(), Config::default())),
        "lowres" => Some((lowres(), Config::default())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::RectPx;
    use crate::world::World;

    #[test]
    fn all_fixtures_resolve_sorted_and_disjoint() {
        for name in ALL {
            let (ms, _) = by_name(name).unwrap_or_else(|| panic!("{name} missing"));
            assert!(!ms.is_empty(), "{name}");
            for w in ms.windows(2) {
                assert!((w[0].x, w[0].y) <= (w[1].x, w[1].y), "{name} not sorted");
            }
            let rs: Vec<RectPx> = ms.iter().map(|m| RectPx::new(m.x, m.y, m.w_px, m.h_px)).collect();
            for i in 0..rs.len() {
                for j in i + 1..rs.len() {
                    assert!(rs[i].intersect(&rs[j]).is_none(), "{name} overlaps");
                }
            }
        }
    }

    #[test]
    fn extra_fixtures_resolve_and_build_the_shapes_they_name() {
        for name in EXTRA {
            let (ms, cfg) = by_name(name).unwrap_or_else(|| panic!("{name} missing"));
            assert!(!ms.is_empty(), "{name}");
            let w = World::build(&ms, &cfg);
            assert_eq!(w.screens.len(), ms.len(), "{name}");
        }
        let owned = |n: &str| {
            let (ms, c) = by_name(n).unwrap();
            let w = World::build(&ms, &c);
            w.screens.iter().filter(|s| !s.mirror).map(|s| s.visible).collect::<Vec<_>>()
        };
        // Stacked: the same x, the lower one lower. Mirrored: only one screen counts.
        let st = owned("stacked");
        assert!((st[0].x - st[1].x).abs() < 1e-6 && st[1].y > st[0].bottom() - 1e-6, "{st:?}");
        assert_eq!(owned("mirrored").len(), 1);
        // Under the seam: the laptop's centre is within a few mm of the externals' shared edge.
        let us = owned("under-seam");
        assert_eq!(us.len(), 3);
        let (lap, ext): (Vec<crate::geom::RectMm>, Vec<crate::geom::RectMm>) = us.iter().partition(|r| r.w < 400.0);
        let seam = (ext[0].right() + ext[1].x) / 2.0;
        assert!((lap[0].x + lap[0].w / 2.0 - seam).abs() < 10.0, "{us:?}");
        assert!(lap[0].y > ext[0].bottom());
        // Below one: under the first external only.
        let bo = owned("below-one");
        assert!((bo[1].x + bo[1].w / 2.0 - (bo[0].x + bo[0].w / 2.0)).abs() < 10.0, "{bo:?}");
        assert!(bo[1].y > bo[0].bottom());
        assert_eq!(owned("small")[0].w, 120.0);
    }

    #[test]
    fn docked_fixture_is_consistent() {
        let (ms, cfg) = by_name("docked").unwrap();
        assert_eq!(ms.len(), 3);
        assert_eq!(World::build(&ms, &cfg).screens.len(), 3);
        let edids: Vec<&str> = ms.iter().map(|m| m.edid.as_deref().unwrap()).collect();
        assert_eq!(edids, vec![EXT, EXT, LAP]);
        let cfg_edids: Vec<&str> = cfg.screen.iter().map(|c| c.matcher.edid.as_str()).collect();
        assert_eq!(cfg_edids, vec![EXT, EXT, LAP]);
    }

    #[test]
    fn docked_config_with_laptop_only_gives_one_screen_tank() {
        // Undocked: the same layout.toml must still work with only the laptop present.
        let w = World::build(&mobile(), &docked_config());
        assert_eq!(w.screens.len(), 1);
        assert!(w.water_area_mm2() > 0.0);
    }
}
