use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Full,
    Low,
    Paused,
}

impl Mode {
    /// Target frame rate. `Paused` never renders and the saver ignores its value: it polls
    /// power state every `saver::PAUSED_POLL` instead.
    pub fn fps(self) -> u32 {
        match self {
            Mode::Full => 30,
            Mode::Low => 10,
            Mode::Paused => 1,
        }
    }
}

pub fn decide(on_ac: bool, display_on: bool) -> Mode {
    match (display_on, on_ac) {
        (false, _) => Mode::Paused,
        (true, true) => Mode::Full,
        (true, false) => Mode::Low,
    }
}

/// `force_full` (smoke runs on invisible windows) keeps the saver drawing whatever the power state.
pub fn decide_forced(force_full: bool, on_ac: bool, display_on: bool) -> Mode {
    if force_full {
        Mode::Full
    } else {
        decide(on_ac, display_on)
    }
}

fn read_trim(p: PathBuf) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}

/// AC if any Mains supply is online, or if there is no Mains supply at all (desktop).
pub fn on_ac_from(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return true };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    let mut found = false;
    for p in paths {
        if read_trim(p.join("type")).as_deref() != Some("Mains") {
            continue;
        }
        found = true;
        if read_trim(p.join("online")).as_deref() == Some("1") {
            return true;
        }
    }
    !found
}

pub fn on_ac() -> bool {
    on_ac_from(Path::new("/sys/class/power_supply"))
}

/// False only when DPMS is enabled and the monitor is not On. Errors count as on.
pub fn display_on(conn: &impl Connection) -> bool {
    use x11rb::protocol::dpms::{ConnectionExt as _, DPMSMode};
    match conn.dpms_info().ok().and_then(|c| c.reply().ok()) {
        Some(r) => !r.state || r.power_level == DPMSMode::ON,
        None => true,
    }
}

/// Rate-limited polling: AC every 5 s, DPMS every 1 s.
pub struct PowerWatch {
    ac: bool,
    display: bool,
    next_ac: Instant,
    next_dpms: Instant,
    force_full: bool,
}

impl PowerWatch {
    pub fn new() -> PowerWatch {
        let now = Instant::now();
        // Read once here, so tests never touch the process environment.
        let force_full = std::env::var("FISHLOCK_FORCE_FULL").is_ok_and(|v| v == "1");
        PowerWatch { ac: true, display: true, next_ac: now, next_dpms: now, force_full }
    }
    pub fn poll(&mut self, conn: &impl Connection) -> Mode {
        let now = Instant::now();
        if now >= self.next_ac {
            self.ac = on_ac();
            self.next_ac = now + Duration::from_secs(5);
        }
        if now >= self.next_dpms {
            self.display = display_on(conn);
            self.next_dpms = now + Duration::from_secs(1);
        }
        decide_forced(self.force_full, self.ac, self.display)
    }
}

impl Default for PowerWatch {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply(root: &Path, name: &str, kind: &str, online: &str) {
        let d = root.join(name);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("type"), format!("{kind}\n")).unwrap();
        std::fs::write(d.join("online"), format!("{online}\n")).unwrap();
    }

    /// Temp dir removed on drop, even when an assertion fails.
    struct Tmp(PathBuf);

    impl std::ops::Deref for Tmp {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn tmp(name: &str) -> Tmp {
        let d = std::env::temp_dir().join(format!("fishlock-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }

    #[test]
    fn decide_table() {
        assert_eq!(decide(true, true), Mode::Full);
        assert_eq!(decide(false, true), Mode::Low);
        assert_eq!(decide(true, false), Mode::Paused);
        assert_eq!(decide(false, false), Mode::Paused);
        assert_eq!(Mode::Full.fps(), 30);
        assert_eq!(Mode::Low.fps(), 10);
    }

    #[test]
    fn force_full_overrides_everything() {
        for ac in [true, false] {
            for on in [true, false] {
                assert_eq!(decide_forced(true, ac, on), Mode::Full);
                assert_eq!(decide_forced(false, ac, on), decide(ac, on));
            }
        }
    }

    #[test]
    fn ac_detection() {
        let d = tmp("ac");
        supply(&d, "ADP0", "Mains", "1");
        supply(&d, "BAT0", "Battery", "1");
        assert!(on_ac_from(&d));
        let d = tmp("bat");
        supply(&d, "ADP0", "Mains", "0");
        assert!(!on_ac_from(&d));
        let d = tmp("desktop");
        supply(&d, "usb", "USB", "1");
        assert!(on_ac_from(&d));
    }
}
