use serde::Deserialize;
use std::path::PathBuf;

/// `~/.config/fishlock/layout.toml`
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub screen: Vec<ScreenCfg>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenCfg {
    #[serde(rename = "match")]
    pub matcher: Matcher,
    /// Top-left of the *visible* area, mm, tank frame.
    pub origin_mm: [f64; 2],
    /// Visible size; defaults to the EDID size.
    pub size_mm: Option<[f64; 2]>,
    /// left, right, top, bottom
    #[serde(default)]
    pub bezel_mm: [f64; 4],
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Matcher {
    pub edid: String,
    /// Left-to-right rank among monitors with this same EDID.
    pub x_order: Option<usize>,
}

impl Config {
    pub fn parse(s: &str) -> anyhow::Result<Config> {
        Ok(toml::from_str(s)?)
    }

    /// `$FISHLOCK_CONFIG`, else `~/.config/fishlock/layout.toml`; missing file = empty config.
    pub fn load_default() -> anyhow::Result<Config> {
        let path = std::env::var_os("FISHLOCK_CONFIG").map(PathBuf::from).or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/fishlock/layout.toml"))
        });
        match path {
            Some(p) if p.exists() => Self::parse(&std::fs::read_to_string(p)?),
            _ => Ok(Config::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_keys() {
        let r = Config::parse(
            r#"
            [[screen]]
            match = { edid = "AAA-0001-00000001" }
            origin_mm = [0, 0]
            bezels_mm = [8, 8, 8, 8]
            "#,
        );
        assert!(r.is_err());
        let r = Config::parse(
            r#"
            [[screen]]
            match = { edid = "AAA-0001-00000001", xorder = 1 }
            origin_mm = [0, 0]
            "#,
        );
        assert!(r.is_err());
    }

    #[test]
    fn parses_screens_with_integers_and_x_order() {
        let c = Config::parse(
            r#"
            [[screen]]
            match = { edid = "AAA-0001-00000001", x_order = 1 }
            origin_mm = [613, 0]
            bezel_mm = [8, 8, 8, 20]

            [[screen]]
            match = { edid = "LAP-0001-00000000" }
            origin_mm = [740.5, 460]
            size_mm = [344, 215]
            "#,
        )
        .unwrap();
        assert_eq!(c.screen.len(), 2);
        assert_eq!(c.screen[0].matcher.x_order, Some(1));
        assert_eq!(c.screen[0].origin_mm, [613.0, 0.0]);
        assert_eq!(c.screen[0].bezel_mm, [8.0, 8.0, 8.0, 20.0]);
        assert_eq!(c.screen[1].bezel_mm, [0.0; 4]);
        assert_eq!(c.screen[1].size_mm, Some([344.0, 215.0]));
    }

    #[test]
    fn empty_is_valid() {
        assert!(Config::parse("").unwrap().screen.is_empty());
    }
}
