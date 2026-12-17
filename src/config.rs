use serde::Deserialize;
use std::path::PathBuf;

/// `~/.config/fishlock/layout.toml`
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub screen: Vec<ScreenCfg>,
    /// Named alternatives for different monitor setups (docked, undocked...).
    #[serde(default)]
    pub layout: Vec<LayoutCfg>,
}

/// One named monitor arrangement; both keys required so a typo can't yield a silent empty layout.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutCfg {
    pub name: String,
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

    /// "default" (the top-level `[[screen]]` list, if non-empty) first, then every `[[layout]]` in
    /// file order, so old single-layout files keep working and callers pick the first that matches.
    pub fn profiles(&self) -> Vec<(&str, &[ScreenCfg])> {
        let mut v = Vec::new();
        if !self.screen.is_empty() {
            v.push(("default", self.screen.as_slice()));
        }
        v.extend(self.layout.iter().map(|l| (l.name.as_str(), l.screen.as_slice())));
        v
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

    /// A mistyped top-level table (`[[screens]]`, `[[layouts]]`) must be an error, not an empty
    /// config: the callers turn an error into automatic placement plus a logged warning.
    #[test]
    fn rejects_unknown_top_level_keys_and_the_error_path_places_automatically() {
        let screen = "match = { edid = \"AAA-0001-00000001\" }\norigin_mm = [0, 0]";
        for head in ["[[screens]]", "[[layouts]]", "colour = 1\n[[screen]]"] {
            let text = format!("{head}\n{screen}\n");
            let err = Config::parse(&text).expect_err(head);
            assert!(format!("{err:#}").contains("unknown field"), "{head}: {err:#}");
        }
        // The callers' fallback: the same as no file at all.
        let (ms, _) = crate::fixtures::by_name("docked").unwrap();
        let fallback = Config::parse("[[screens]]\n").unwrap_or_else(|_| Config::default());
        let auto = crate::world::World::build(&ms, &Config::default());
        let got = crate::world::World::build(&ms, &fallback);
        assert_eq!(got.source, auto.source);
        assert_eq!(format!("{:?}", got.screens), format!("{:?}", auto.screens));
        // The old format (top-level `[[screen]]`) and the new one still parse.
        let old = Config::parse(&format!("[[screen]]\n{screen}\n")).unwrap();
        assert_eq!(old.screen.len(), 1);
        let new = Config::parse(&format!("[[layout]]\nname = \"a\"\n[[layout.screen]]\n{screen}\n")).unwrap();
        assert_eq!(new.layout.len(), 1);
        assert!(Config::parse("").is_ok());
    }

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

    const SCREEN: &str = r#"
        match = { edid = "AAA-0001-00000001", x_order = 0 }
        origin_mm = [0, 0]
        size_mm = [597, 336]
        bezel_mm = [7, 7, 7, 18]
    "#;

    #[test]
    fn old_format_is_one_default_profile() {
        let c = Config::parse(&format!("[[screen]]\n{SCREEN}")).unwrap();
        let p = c.profiles();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].0, "default");
        assert_eq!(p[0].1.len(), 1);
    }

    #[test]
    fn parses_layout_profiles() {
        let c = Config::parse(&format!("[[layout]]\nname = \"desk-docked\"\n[[layout.screen]]\n{SCREEN}")).unwrap();
        let p = c.profiles();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].0, "desk-docked");
        assert_eq!(p[0].1[0].size_mm, Some([597.0, 336.0]));
    }

    #[test]
    fn default_comes_first_then_layouts_in_order() {
        let c = Config::parse(&format!(
            "[[screen]]\n{SCREEN}\n[[layout]]\nname = \"b\"\n[[layout.screen]]\n{SCREEN}\n[[layout]]\nname = \"a\"\n[[layout.screen]]\n{SCREEN}"
        ))
        .unwrap();
        let names: Vec<&str> = c.profiles().iter().map(|p| p.0).collect();
        assert_eq!(names, ["default", "b", "a"]);
    }

    #[test]
    fn layout_rejects_unknown_keys() {
        assert!(Config::parse("[[layout]]\nname = \"x\"\nscreen = []\nfoo = 1").is_err());
        assert!(Config::parse(&format!(
            "[[layout]]\nname = \"x\"\n[[layout.screen]]\n{SCREEN}\nbezels_mm = [1, 1, 1, 1]"
        ))
        .is_err());
    }

    #[test]
    fn empty_config_has_no_profiles() {
        assert!(Config::parse("").unwrap().profiles().is_empty());
    }
}
