//! Monitor layouts for tests and `render-png --fixture`.
use crate::config::Config;
use crate::monitors::MonitorInfo;

pub const EXT: &str = "EXT-2700-00000001";
pub const LAP: &str = "LAP-0001-00000000";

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

pub fn by_name(name: &str) -> Option<(Vec<MonitorInfo>, Config)> {
    match name {
        "docked" => Some((docked(), docked_config())),
        "mobile" => Some((mobile(), Config::default())),
        "tiny" => Some((tiny(), Config::default())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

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
