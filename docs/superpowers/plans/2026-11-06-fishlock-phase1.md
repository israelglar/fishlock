# fishlock Phase 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A working xsecurelock saver (`fishlock`) that renders one continuous pixel-art aquarium across all monitors, plus the `fishlock-lock` wrapper, offscreen render/inspection tools, and `preview`/`calibrate` commands.

**Architecture:** Pure, deterministic simulation in millimetres (`world` + `sim`) shared by every per-monitor saver process via seed + epoch env vars; a damage-tracking pixel renderer draws one monitor's slice into a framebuffer; `present` uploads only dirty rects through XShm (PutImage fallback). Spec: `docs/superpowers/specs/2026-11-06-fishlock-design.md`.

**Tech Stack:** Rust 2021 (cargo 1.99), `x11rb` 0.14 (randr, shm, dpms), `serde` + `toml`, `signal-hook`, `libc`, `png`, `anyhow`. xsecurelock 1.9.0 (installed).

---

## Ground rules (read before every task)

- **Go-ahead rule (user):** you MAY run anything that does not take over the displays: `cargo build`, `cargo test`, `cargo run -- render-png ...`, `cargo run -- state-hash ...`, `cargo run -- monitors` (read-only X query). You MUST NOT run without the user's explicit go-ahead: `fishlock preview`, `fishlock calibrate`, `fishlock-lock`, `xsecurelock`, or anything that creates fullscreen windows or locks the screen. Tasks 17–18 are gated.
- Do not touch `~/.config/i3/config` or xss-lock (live lock path) in this plan except Task 18 step "Rollout", which has its own go-ahead.
- Commits: Conventional Commits, English, **no `Co-Authored-By` trailer** (user rule in `~/projects/CLAUDE.md`).
- Working directory for every command: `~/projects/fishlock`. Cargo is at `~/.cargo/bin/cargo` (use `cargo` if it is on PATH).
- Determinism rules for `src/sim/**` and `src/world.rs`: no `HashMap`/`HashSet`, no threads, no `rand` crate, no clock reads. RNG only via `crate::rng::Rng`.

## File structure

```
Cargo.toml
.gitignore
scripts/fishlock-lock            # wrapper: env + exec xsecurelock
src/main.rs                      # thin CLI dispatch
src/lib.rs                       # module list
src/cli.rs                       # subcommands: monitors, render-png, state-hash, preview/calibrate
src/geom.rs                      # V2, RectMm, RectPx
src/rng.rs                       # SplitMix64 deterministic RNG + mix()
src/edid.rs                      # EDID bytes -> "MFG-PROD-SERIAL" key
src/config.rs                    # layout.toml parsing
src/monitors.rs                  # MonitorInfo + RandR query
src/fixtures.rs                  # docked / mobile / tiny monitor fixtures (tests + render-png)
src/world.rs                     # physical tank: screens, surface, seabed(x), floor(x)
src/sim/mod.rs                   # State, Sim (segments, fast-forward), step_index, hash
src/sim/scene.rs                 # species table, new_scene()
src/sim/step.rs                  # boids, confinement, bubbles
src/render/mod.rs                # Renderer trait, make()
src/render/framebuffer.rs        # Framebuffer (XRGB u32)
src/render/viewport.rs           # mm <-> px for one screen
src/render/damage.rs             # merge / finalize dirty rects
src/render/pixel/mod.rs          # PixelRenderer (items, damage, draw)
src/render/pixel/sprites.rs      # sprite art + palettes
src/render/pixel/backdrop.rs     # water gradient + ground
src/render/calibrate.rs          # alignment grid renderer
src/png_out.rs                   # PNG writing + overview composite
src/power.rs                     # AC / DPMS -> Mode
src/present.rs                   # locate window, pick screen, XShm/PutImage upload
src/saver.rs                     # saver main loop
tests/cross_process.rs           # two processes -> same state hash
tests/invariants.rs              # 1 h simulated, fish stay in water, schools cohere
tests/budget.rs                  # one segment fast-forward < 0.5 s (release)
tests/snapshot.rs                # golden hashes of pixel frames
tests/snapshots/pixel_docked.txt # blessed after visual check
```

---

### Task 1: Scaffold the crate

**Files:**
- Create: `Cargo.toml`, `.gitignore`, `src/lib.rs`, `src/main.rs`

- [ ] **Step 1: Write `Cargo.toml`**

```toml
[package]
name = "fishlock"
version = "0.1.0"
edition = "2021"

[dependencies]
x11rb = { version = "0.14", features = ["randr", "shm", "dpms"] }
serde = { version = "1", features = ["derive"] }
toml = "1"
signal-hook = "0.4"
libc = "0.2"
png = "0.18"
anyhow = "1"

[profile.release]
debug = 1
```

- [ ] **Step 2: Write `.gitignore`**

```
/target
```

- [ ] **Step 3: Write `src/lib.rs`** (modules are added one per task)

```rust
//! fishlock: animated multi-monitor fish-tank saver for xsecurelock.
```

- [ ] **Step 4: Write `src/main.rs`**

```rust
fn main() {
    eprintln!("fishlock: not implemented yet");
    std::process::exit(2);
}
```

- [ ] **Step 5: Build**

Run: `cargo build`
Expected: compiles (downloads crates), no errors. If a dependency version does not resolve, use the newest compatible minor and note it in the commit message.

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock .gitignore src/
git commit -m "chore: scaffold fishlock crate"
```

---

### Task 2: Geometry and deterministic RNG

**Files:**
- Create: `src/geom.rs`, `src/rng.rs`
- Modify: `src/lib.rs`

- [ ] **Step 1: Add modules to `src/lib.rs`**

```rust
//! fishlock: animated multi-monitor fish-tank saver for xsecurelock.
pub mod geom;
pub mod rng;
```

- [ ] **Step 2: Write `src/geom.rs` with tests**

```rust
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
    fn rect_mm_grow_and_contains() {
        let r = RectMm { x: 10.0, y: 0.0, w: 100.0, h: 50.0 }.grow(1.0, 2.0, 3.0, 4.0);
        assert_eq!(r, RectMm { x: 9.0, y: -3.0, w: 103.0, h: 57.0 });
        assert!(r.contains_x(9.0));
        assert!(!r.contains_x(112.0));
    }
}
```

- [ ] **Step 3: Write `src/rng.rs` with tests**

```rust
/// SplitMix64: tiny, fast, fully deterministic across processes.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }
}

/// Derive a new seed from two values (used for per-segment scenes).
pub fn mix(a: u64, b: u64) -> u64 {
    Rng::new(a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15)).next_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn f64_in_unit_interval() {
        let mut r = Rng::new(1);
        for _ in 0..10_000 {
            let v = r.f64();
            assert!((0.0..1.0).contains(&v));
        }
    }

    #[test]
    fn mix_separates_segments() {
        assert_ne!(mix(7, 0), mix(7, 1));
        assert_eq!(mix(7, 3), mix(7, 3));
    }
}
```

- [ ] **Step 4: Run tests**

Run: `cargo test --lib -- geom rng`
Expected: 5 tests pass. (Writing tests and code together is fine here: these are leaf utilities.)

- [ ] **Step 5: Commit**

```bash
git add src/
git commit -m "feat: geometry types and deterministic rng"
```

---

### Task 3: EDID keys and layout config

**Files:**
- Create: `src/edid.rs`, `src/config.rs`
- Modify: `src/lib.rs` (add `pub mod config;` and `pub mod edid;`, keep alphabetical order)

- [ ] **Step 1: Write the failing tests in `src/edid.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn header(mfg: [u8; 2], product: u16, serial: u32) -> Vec<u8> {
        let mut e = vec![0, 255, 255, 255, 255, 255, 255, 0];
        e.extend_from_slice(&mfg);
        e.extend_from_slice(&product.to_le_bytes());
        e.extend_from_slice(&serial.to_le_bytes());
        e.resize(128, 0);
        e
    }

    #[test]
    fn decodes_manufacturer_product_serial() {
        // "DEL" = D(4)<<10 | E(5)<<5 | L(12) = 0x10AC
        assert_eq!(edid_key(&header([0x10, 0xAC], 0x2700, 1)).as_deref(), Some("DEL-2700-00000001"));
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(edid_key(&[1, 2, 3]), None);
        assert_eq!(edid_key(&[0u8; 128]), None);
    }
}
```

- [ ] **Step 2: Add `pub mod edid;` to lib.rs and run the test to see it fail**

Run: `cargo test --lib edid`
Expected: FAIL to compile with "cannot find function `edid_key`".

- [ ] **Step 3: Implement `edid_key` above the tests in `src/edid.rs`**

```rust
/// Stable monitor identity from a raw EDID blob: "MFG-PRODUCT-SERIAL",
/// e.g. "DEL-2700-00000001". Connector names are not stable (DisplayLink).
pub fn edid_key(edid: &[u8]) -> Option<String> {
    const MAGIC: [u8; 8] = [0, 255, 255, 255, 255, 255, 255, 0];
    if edid.len() < 16 || edid[0..8] != MAGIC {
        return None;
    }
    let m = u16::from_be_bytes([edid[8], edid[9]]);
    let ch = |v: u16| (b'A' - 1 + (v & 0x1f) as u8) as char;
    let mfg: String = [ch(m >> 10), ch(m >> 5), ch(m)].iter().collect();
    let product = u16::from_le_bytes([edid[10], edid[11]]);
    let serial = u32::from_le_bytes([edid[12], edid[13], edid[14], edid[15]]);
    Some(format!("{mfg}-{product:04X}-{serial:08X}"))
}
```

- [ ] **Step 4: Run** `cargo test --lib edid` — Expected: 2 pass.

- [ ] **Step 5: Write `src/config.rs` (tests first, at the bottom)**

```rust
use serde::Deserialize;
use std::path::PathBuf;

/// `~/.config/fishlock/layout.toml`
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub screen: Vec<ScreenCfg>,
}

#[derive(Debug, Clone, Deserialize)]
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
```

- [ ] **Step 6: Add `pub mod config;`, run** `cargo test --lib config` — Expected: 2 pass.

- [ ] **Step 7: Commit**

```bash
git add src/
git commit -m "feat: edid keys and layout config parsing"
```

---

### Task 4: Monitor info and fixtures

**Files:**
- Create: `src/monitors.rs`, `src/fixtures.rs`
- Modify: `src/lib.rs` (add `pub mod fixtures;`, `pub mod monitors;`)

- [ ] **Step 1: Write `src/monitors.rs` (data only; the X query comes in Task 13)**

```rust
/// One RandR monitor as seen in the X root window.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorInfo {
    pub x: i32,
    pub y: i32,
    pub w_px: i32,
    pub h_px: i32,
    pub w_mm: f64,
    pub h_mm: f64,
    pub edid: Option<String>,
}
```

- [ ] **Step 2: Write `src/fixtures.rs`**

```rust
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
```

- [ ] **Step 3: Build** — Run: `cargo build` — Expected: compiles.

- [ ] **Step 4: Commit**

```bash
git add src/
git commit -m "feat: monitor info type and layout fixtures"
```

---

### Task 5: World — screen assignment and geometry

**Files:**
- Create: `src/world.rs`
- Modify: `src/lib.rs` (add `pub mod world;`)

- [ ] **Step 1: Write failing tests at the bottom of `src/world.rs`**

```rust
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
```

- [ ] **Step 2: Add `pub mod world;` and run** `cargo test --lib world` — Expected: FAIL to compile ("cannot find type `World`").

- [ ] **Step 3: Implement the top of `src/world.rs`**

```rust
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
```

- [ ] **Step 4: Run** `cargo test --lib world` — Expected: 6 pass.

- [ ] **Step 5: Commit**

```bash
git add src/
git commit -m "feat: world screens in mm with edid tie-break and fallback"
```

---

### Task 6: World — seabed, floor, water area

**Files:**
- Modify: `src/world.rs`

- [ ] **Step 1: Add failing tests to the `tests` module in `src/world.rs`**

```rust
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
```

- [ ] **Step 2: Run** `cargo test --lib world` — Expected: FAIL to compile (`floor`, `seabed`, `shown`, `water_area_mm2` missing).

- [ ] **Step 3: Add methods to `impl World`**

```rust
    /// Screen with the lowest outer bottom among those whose outer rect spans x.
    fn defining(&self, x: f64) -> Option<&Screen> {
        let mut best: Option<&Screen> = None;
        for s in self.screens.iter().filter(|s| s.outer.contains_x(x)) {
            match best {
                Some(b) if b.outer.bottom() >= s.outer.bottom() => {}
                _ => best = Some(s),
            }
        }
        best
    }

    fn clamp_x(&self, x: f64) -> f64 {
        x.clamp(self.x_min, self.x_max - 1e-9)
    }

    /// Height field of the tank bottom (outer rects), interpolated across horizontal gaps.
    pub fn seabed(&self, x: f64) -> f64 {
        let x = self.clamp_x(x);
        if let Some(s) = self.defining(x) {
            return s.outer.bottom();
        }
        let left = self.screens.iter().map(|s| s.outer.right()).filter(|&r| r <= x).fold(f64::NEG_INFINITY, f64::max);
        let right = self.screens.iter().map(|s| s.outer.x).filter(|&l| l > x).fold(f64::INFINITY, f64::min);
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
```

- [ ] **Step 4: Run** `cargo test --lib world` — Expected: 9 pass.

- [ ] **Step 5: Commit**

```bash
git add src/world.rs
git commit -m "feat: seabed height field and single floor boundary"
```

---

### Task 7: Simulation — state, scene, step

**Files:**
- Create: `src/sim/mod.rs`, `src/sim/scene.rs`, `src/sim/step.rs`
- Modify: `src/lib.rs` (add `pub mod sim;`)

- [ ] **Step 1: Write `src/sim/mod.rs`**

```rust
//! Pure deterministic tank. No X, no clock reads (except `now_ns`, used by callers), no HashMap.
mod scene;
mod step;

pub use scene::{new_scene, Species, SPECIES};

use crate::geom::V2;
use crate::rng::Rng;
use crate::world::World;

pub const STEP_HZ: u64 = 30;
pub const DT: f64 = 1.0 / STEP_HZ as f64;
/// 30 minutes of steps. Bounds fast-forward on every saver start.
pub const SEGMENT_STEPS: u64 = 30 * 60 * STEP_HZ;
/// Plants animate at 10 Hz.
pub const PLANT_DIV: u64 = STEP_HZ / 10;

#[derive(Clone, Debug)]
pub struct Fish {
    pub pos: V2,
    pub vel: V2,
    pub species: u8,
    pub school: u8,
    pub len: f64,
}

#[derive(Clone, Debug)]
pub struct Bubble {
    pub pos: V2,
    pub r: f64,
    pub phase: f64,
}

#[derive(Clone, Debug)]
pub struct Plant {
    pub x: f64,
    pub base_y: f64,
    pub height: f64,
    pub phase: f64,
}

#[derive(Clone, Debug)]
pub struct State {
    pub segment: u64,
    pub local_step: u64,
    pub fish: Vec<Fish>,
    pub bubbles: Vec<Bubble>,
    pub plants: Vec<Plant>,
    pub vents: Vec<f64>,
    rng: Rng,
}

fn fnv(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x0100_0000_01b3);
    }
}

impl State {
    pub fn time(&self) -> f64 {
        self.local_step as f64 * DT
    }
    pub fn plant_tick(&self) -> u64 {
        self.local_step / PLANT_DIV
    }
    /// Sway factor, quantised to the 10 Hz tick so partial and full redraws agree.
    pub fn plant_sway(&self, p: &Plant) -> f64 {
        let t = self.plant_tick() as f64 * (PLANT_DIV as f64 * DT);
        0.25 * (t * 0.9 + p.phase).sin()
    }
    pub fn hash(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325;
        fnv(&mut h, self.segment);
        fnv(&mut h, self.local_step);
        for f in &self.fish {
            for v in [f.pos.x, f.pos.y, f.vel.x, f.vel.y] {
                fnv(&mut h, v.to_bits());
            }
        }
        for b in &self.bubbles {
            fnv(&mut h, b.pos.x.to_bits());
            fnv(&mut h, b.pos.y.to_bits());
        }
        for p in &self.plants {
            fnv(&mut h, p.x.to_bits());
        }
        h
    }
}

/// Global step index for wall-clock time `now_ns` (exact integer math).
pub fn step_index(epoch_ns: u64, now_ns: u64) -> u64 {
    (now_ns.saturating_sub(epoch_ns) as u128 * STEP_HZ as u128 / 1_000_000_000) as u64
}

pub fn now_ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}

pub struct Sim {
    world: World,
    seed: u64,
    pub state: State,
}

impl Sim {
    pub fn new(world: World, seed: u64, step: u64) -> Sim {
        let state = new_scene(&world, seed, step / SEGMENT_STEPS);
        let mut sim = Sim { world, seed, state };
        sim.advance_to(step);
        sim
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// Move to global `step`. Returns true if the scene was replaced (caller must redraw fully).
    pub fn advance_to(&mut self, step: u64) -> bool {
        let seg = step / SEGMENT_STEPS;
        let local = step % SEGMENT_STEPS;
        let mut reset = false;
        if seg != self.state.segment || local < self.state.local_step {
            self.state = new_scene(&self.world, self.seed, seg);
            reset = true;
        }
        while self.state.local_step < local {
            step::step(&self.world, &mut self.state);
        }
        reset
    }
}
```

- [ ] **Step 2: Write `src/sim/scene.rs`**

```rust
use super::{Fish, Plant, State};
use crate::geom::V2;
use crate::rng::{mix, Rng};
use crate::world::World;

pub struct Species {
    pub len: f64,
    pub min_speed: f64,
    pub max_speed: f64,
}

/// Lengths match the pixel sprites (sprite width in art px × 1.5 mm).
pub const SPECIES: [Species; 3] = [
    Species { len: 18.0, min_speed: 25.0, max_speed: 70.0 }, // small schooling
    Species { len: 24.0, min_speed: 20.0, max_speed: 55.0 }, // medium
    Species { len: 33.0, min_speed: 15.0, max_speed: 40.0 }, // large loner
];

fn shown_width(world: &World) -> f64 {
    world.screens.iter().map(|s| s.visible.w).sum()
}

fn random_shown_x(world: &World, rng: &mut Rng) -> f64 {
    for _ in 0..1000 {
        let x = rng.range(world.x_min, world.x_max);
        if world.shown(x) {
            return x;
        }
    }
    let v = &world.screens[0].visible;
    v.x + v.w / 2.0
}

fn random_water_point(world: &World, rng: &mut Rng, margin: f64) -> V2 {
    for _ in 0..1000 {
        let x = random_shown_x(world, rng);
        let lo = world.surface + margin;
        let hi = world.floor(x) - margin;
        if hi > lo {
            return V2::new(x, rng.range(lo, hi));
        }
    }
    let v = &world.screens[0].visible;
    V2::new(v.x + v.w / 2.0, v.y + v.h / 2.0)
}

pub fn new_scene(world: &World, seed: u64, segment: u64) -> State {
    let mut rng = Rng::new(mix(seed, segment));
    let area_m2 = world.water_area_mm2() / 1e6;
    let n = ((area_m2 * 24.0).round() as usize).clamp(4, 12);
    let mut fish = Vec::with_capacity(n);
    for i in 0..n {
        let species: u8 = match i % 4 {
            0 | 1 => 0,
            2 => 1,
            _ => 2,
        };
        let sp = &SPECIES[species as usize];
        let pos = random_water_point(world, &mut rng, 30.0);
        let flip = if rng.f64() < 0.5 { 0.0 } else { std::f64::consts::PI };
        let angle = rng.range(-0.4, 0.4) + flip;
        let speed = (sp.min_speed + sp.max_speed) / 2.0;
        fish.push(Fish { pos, vel: V2::new(angle.cos(), angle.sin()) * speed, species, school: species, len: sp.len });
    }
    let shown = shown_width(world);
    let n_plants = ((shown / 80.0).round() as usize).clamp(3, 14);
    let mut plants = Vec::with_capacity(n_plants);
    for _ in 0..n_plants {
        let x = random_shown_x(world, &mut rng);
        let base_y = world.floor(x);
        let height = rng.range(40.0, 140.0).min(base_y - world.surface - 30.0).max(10.0);
        plants.push(Plant { x, base_y, height, phase: rng.range(0.0, std::f64::consts::TAU) });
    }
    let n_vents = if shown > 600.0 { 3 } else { 1 };
    let vents = (0..n_vents).map(|_| random_shown_x(world, &mut rng)).collect();
    State { segment, local_step: 0, fish, bubbles: Vec::new(), plants, vents, rng }
}
```

- [ ] **Step 3: Write `src/sim/step.rs`**

```rust
use super::scene::SPECIES;
use super::{Bubble, Fish, State, DT};
use crate::geom::V2;
use crate::world::World;

pub fn step(world: &World, s: &mut State) {
    step_fish(world, s);
    step_bubbles(world, s);
    s.local_step += 1;
}

fn avoid(world: &World, p: V2, len: f64) -> V2 {
    const MARGIN: f64 = 40.0;
    const K: f64 = 150.0;
    let push = |gap: f64| if gap < MARGIN { K * (1.0 - gap / MARGIN).min(2.0) } else { 0.0 };
    let mut a = V2::ZERO;
    a.x += push(p.x - world.x_min);
    a.x -= push(world.x_max - p.x);
    a.y += push(p.y - world.surface);
    a.y -= push(world.floor(p.x) - p.y);
    // Cliff walls to either side.
    for dx in [-1.5 * len, 1.5 * len] {
        if world.floor(p.x + dx) - p.y < MARGIN * 0.5 {
            a.x -= dx.signum() * K;
        }
    }
    a
}

/// Hard invariant: fish stay strictly inside the water.
fn confine(world: &World, f: &mut Fish, prev: V2) {
    const M: f64 = 2.0;
    if f.pos.x < world.x_min + M {
        f.pos.x = world.x_min + M;
        f.vel.x = f.vel.x.abs();
    }
    if f.pos.x > world.x_max - M {
        f.pos.x = world.x_max - M;
        f.vel.x = -f.vel.x.abs();
    }
    if f.pos.y < world.surface + M {
        f.pos.y = world.surface + M;
        f.vel.y = f.vel.y.abs();
    }
    if f.pos.y > world.floor(f.pos.x) - M {
        if f.pos.y <= world.floor(prev.x) - M {
            // Swam sideways into a cliff: bounce off it instead of teleporting up.
            f.pos.x = prev.x;
            f.vel.x = -f.vel.x;
        } else {
            f.pos.y = world.floor(f.pos.x) - M;
            f.vel.y = -f.vel.y.abs();
        }
    }
}

fn step_fish(world: &World, s: &mut State) {
    let n = s.fish.len();
    let mut acc = Vec::with_capacity(n);
    for i in 0..n {
        let fi = &s.fish[i];
        let (mut coh, mut ali, mut sep) = (V2::ZERO, V2::ZERO, V2::ZERO);
        let mut mates = 0.0;
        for j in 0..n {
            if i == j {
                continue;
            }
            let fj = &s.fish[j];
            let d = fj.pos - fi.pos;
            let dist = d.len();
            if fj.school == fi.school && dist < 150.0 {
                coh = coh + d;
                ali = ali + fj.vel;
                mates += 1.0;
            }
            let min_d = (fi.len + fj.len) * 0.6;
            if dist < min_d && dist > 1e-6 {
                sep = sep - d * ((min_d - dist) / dist);
            }
        }
        let mut a = sep * 4.0;
        if mates > 0.0 && fi.species == 0 {
            a = a + coh * (0.6 / mates) + (ali * (1.0 / mates) - fi.vel) * 0.8;
        }
        acc.push(a + avoid(world, fi.pos, fi.len));
    }
    for (f, a) in s.fish.iter_mut().zip(acc) {
        let wander = V2::new(s.rng.range(-20.0, 20.0), s.rng.range(-12.0, 12.0));
        let sp = &SPECIES[f.species as usize];
        let prev = f.pos;
        f.vel = f.vel + (a + wander) * DT;
        let v = f.vel.len();
        f.vel = if v > 1e-9 { f.vel * (v.clamp(sp.min_speed, sp.max_speed) / v) } else { V2::new(sp.min_speed, 0.0) };
        let max_vy = 0.6 * f.vel.len();
        f.vel.y = f.vel.y.clamp(-max_vy, max_vy);
        f.pos = f.pos + f.vel * DT;
        confine(world, f, prev);
    }
}

fn step_bubbles(world: &World, s: &mut State) {
    for i in 0..s.vents.len() {
        if s.rng.f64() < DT / 1.5 {
            let x = s.vents[i] + s.rng.range(-3.0, 3.0);
            let r = s.rng.range(1.0, 2.5);
            let phase = s.rng.range(0.0, std::f64::consts::TAU);
            s.bubbles.push(Bubble { pos: V2::new(x, world.floor(x) - 2.0), r, phase });
        }
    }
    let t = s.time();
    for b in &mut s.bubbles {
        b.pos.y -= 45.0 * DT;
        b.pos.x += (t * 3.0 + b.phase).sin() * 6.0 * DT;
    }
    s.bubbles.retain(|b| b.pos.y > world.surface + b.r && b.pos.y < world.floor(b.pos.x));
}
```

- [ ] **Step 4: Build** — Run: `cargo build` — Expected: compiles (warnings about unused `Sim::world` are fine).

- [ ] **Step 5: Commit**

```bash
git add src/
git commit -m "feat: deterministic tank simulation (boids, bubbles, plants)"
```

---

### Task 8: Simulation tests — determinism, segments, invariants, budget

**Files:**
- Modify: `src/sim/mod.rs` (add tests module)
- Create: `tests/invariants.rs`, `tests/budget.rs`

- [ ] **Step 1: Add unit tests to the bottom of `src/sim/mod.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn docked() -> World {
        let (m, c) = fixtures::by_name("docked").unwrap();
        World::build(&m, &c)
    }

    #[test]
    fn step_index_math() {
        assert_eq!(step_index(0, 1_000_000_000), 30);
        assert_eq!(step_index(5, 0), 0);
        assert_eq!(step_index(1_000, 1_000 + 33_333_334), 1);
    }

    #[test]
    fn same_seed_same_state() {
        let w = docked();
        assert_eq!(Sim::new(w.clone(), 42, 5000).state.hash(), Sim::new(w, 42, 5000).state.hash());
    }

    #[test]
    fn different_seed_differs() {
        let w = docked();
        assert_ne!(Sim::new(w.clone(), 1, 100).state.hash(), Sim::new(w, 2, 100).state.hash());
    }

    #[test]
    fn fast_forward_equals_stepping_across_a_segment_boundary() {
        // Continuous stepping also switches to the new segment's scene at the boundary.
        let w = docked();
        let target = SEGMENT_STEPS + 300;
        let jumped = Sim::new(w.clone(), 9, target);
        let mut walked = Sim::new(w, 9, 0);
        for s in 1..=target {
            walked.advance_to(s);
        }
        assert_eq!(jumped.state.hash(), walked.state.hash());
    }

    #[test]
    fn segment_boundary_resets_scene() {
        let mut s = Sim::new(docked(), 1, SEGMENT_STEPS - 1);
        assert!(!s.advance_to(SEGMENT_STEPS - 1));
        assert!(s.advance_to(SEGMENT_STEPS));
        assert_eq!(s.state.segment, 1);
        assert_eq!(s.state.local_step, 0);
    }

    #[test]
    fn fish_count_scales_with_area() {
        assert_eq!(Sim::new(docked(), 1, 0).state.fish.len(), 12);
        let (m, c) = fixtures::by_name("mobile").unwrap();
        assert_eq!(Sim::new(World::build(&m, &c), 1, 0).state.fish.len(), 4);
    }
}
```

- [ ] **Step 2: Run** `cargo test --lib sim` — Expected: 6 pass. If `fish_count_scales_with_area` fails on docked, print `water_area_mm2()` and adjust the expectation only if the area is legitimately different (the spec requires "scales with area, ≥ 4", not exactly 12).

- [ ] **Step 3: Write `tests/invariants.rs`**

```rust
use fishlock::fixtures;
use fishlock::sim::Sim;
use fishlock::world::World;

fn check_world(name: &str) {
    let (m, c) = fixtures::by_name(name).unwrap();
    let world = World::build(&m, &c);
    let mut sim = Sim::new(world.clone(), 5, 0);
    let mut cohesive = 0;
    let mut samples = 0;
    for step in 1..=108_000u64 {
        // 1 h simulated (crosses one segment boundary)
        sim.advance_to(step);
        for f in &sim.state.fish {
            assert!(f.pos.x > world.x_min && f.pos.x < world.x_max, "{name} step {step}: x out {f:?}");
            assert!(f.pos.y > world.surface, "{name} step {step}: above surface {f:?}");
            assert!(f.pos.y < world.floor(f.pos.x), "{name} step {step}: in ground {f:?}");
        }
        if step % 300 == 0 {
            let school: Vec<_> = sim.state.fish.iter().filter(|f| f.school == 0).collect();
            let n = school.len() as f64;
            let cx = school.iter().map(|f| f.pos.x).sum::<f64>() / n;
            let cy = school.iter().map(|f| f.pos.y).sum::<f64>() / n;
            let spread = school.iter().map(|f| ((f.pos.x - cx).powi(2) + (f.pos.y - cy).powi(2)).sqrt()).sum::<f64>() / n;
            samples += 1;
            if spread < 300.0 {
                cohesive += 1;
            }
        }
    }
    assert!(cohesive * 10 >= samples * 8, "{name}: school cohesive in only {cohesive}/{samples} samples");
}

#[test]
fn docked_fish_stay_in_water_and_school() {
    check_world("docked");
}

#[test]
fn mobile_fish_stay_in_water_and_school() {
    check_world("mobile");
}
```

- [ ] **Step 4: Run** `cargo test --test invariants`

Expected: 2 pass. If cohesion fails, tune only `src/sim/step.rs` constants (cohesion weight `0.6`, neighbour radius `150.0`, wander amplitude) and rerun `cargo test` (all). Do not weaken the position asserts.

- [ ] **Step 5: Write `tests/budget.rs`**

```rust
use fishlock::fixtures;
use fishlock::sim::{Sim, SEGMENT_STEPS};
use fishlock::world::World;
use std::time::Instant;

#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn one_full_segment_fast_forwards_under_half_a_second() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let t = Instant::now();
    let sim = Sim::new(world, 1, SEGMENT_STEPS - 1);
    let e = t.elapsed();
    assert_eq!(sim.state.local_step, SEGMENT_STEPS - 1);
    assert!(e.as_secs_f64() < 0.5, "fast-forward took {e:?}");
}
```

- [ ] **Step 6: Run** `cargo test --release --test budget` — Expected: 1 pass; note the printed time if you run with `-- --nocapture`.

- [ ] **Step 7: Commit**

```bash
git add src/sim/mod.rs tests/
git commit -m "test: sim determinism, segment resets, invariants and budget"
```

---

### Task 9: Render core — framebuffer, viewport, damage

**Files:**
- Create: `src/render/mod.rs`, `src/render/framebuffer.rs`, `src/render/viewport.rs`, `src/render/damage.rs`
- Modify: `src/lib.rs` (add `pub mod render;`)

- [ ] **Step 1: Write `src/render/framebuffer.rs`**

```rust
use crate::geom::RectPx;

/// XRGB pixels, 0x00RRGGBB, row-major.
#[derive(Clone, PartialEq)]
pub struct Framebuffer {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

impl std::fmt::Debug for Framebuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Framebuffer({}x{})", self.w, self.h)
    }
}

impl Framebuffer {
    pub fn new(w: i32, h: i32) -> Framebuffer {
        Framebuffer { w, h, px: vec![0; (w.max(0) * h.max(0)) as usize] }
    }
    pub fn bounds(&self) -> RectPx {
        RectPx::new(0, 0, self.w, self.h)
    }
    pub fn get(&self, x: i32, y: i32) -> u32 {
        self.px[(y * self.w + x) as usize]
    }
    pub fn fill_rect(&mut self, r: RectPx, c: u32) {
        let Some(r) = r.intersect(&self.bounds()) else { return };
        for y in r.y..r.bottom() {
            let row = (y * self.w) as usize;
            self.px[row + r.x as usize..row + r.right() as usize].fill(c);
        }
    }
    /// Copy `r` from a framebuffer of the same size.
    pub fn copy_rect_from(&mut self, src: &Framebuffer, r: RectPx) {
        assert_eq!((self.w, self.h), (src.w, src.h));
        let Some(r) = r.intersect(&self.bounds()) else { return };
        for y in r.y..r.bottom() {
            let a = (y * self.w + r.x) as usize;
            let b = a + r.w as usize;
            self.px[a..b].copy_from_slice(&src.px[a..b]);
        }
    }
    pub fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for p in &self.px {
            h ^= *p as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_is_clipped() {
        let mut fb = Framebuffer::new(4, 4);
        fb.fill_rect(RectPx::new(2, 2, 10, 10), 7);
        assert_eq!(fb.get(3, 3), 7);
        assert_eq!(fb.get(1, 1), 0);
    }
}
```

- [ ] **Step 2: Write `src/render/viewport.rs`**

```rust
use crate::geom::V2;
use crate::world::Screen;

/// One screen's mapping between tank mm and its window pixels.
#[derive(Clone, Debug)]
pub struct Viewport {
    pub screen: Screen,
    pub w: i32,
    pub h: i32,
    pub ppm_x: f64,
    pub ppm_y: f64,
}

impl Viewport {
    pub fn new(screen: &Screen, w: i32, h: i32) -> Viewport {
        Viewport { screen: screen.clone(), w, h, ppm_x: w as f64 / screen.visible.w, ppm_y: h as f64 / screen.visible.h }
    }
    pub fn to_px(&self, p: V2) -> (f64, f64) {
        ((p.x - self.screen.visible.x) * self.ppm_x, (p.y - self.screen.visible.y) * self.ppm_y)
    }
    pub fn to_mm(&self, x: f64, y: f64) -> V2 {
        V2::new(self.screen.visible.x + x / self.ppm_x, self.screen.visible.y + y / self.ppm_y)
    }
}
```

- [ ] **Step 3: Write `src/render/damage.rs` with tests**

```rust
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
```

- [ ] **Step 4: Write `src/render/mod.rs`** (renderers registered in later tasks)

```rust
pub mod damage;
pub mod framebuffer;
pub mod viewport;

pub use framebuffer::Framebuffer;
pub use viewport::Viewport;

use crate::geom::RectPx;
use crate::sim::State;
use crate::world::World;

pub trait Renderer {
    /// Build the static backdrop for this screen; the next draw is a full frame.
    fn prepare(&mut self, world: &World, vp: &Viewport);
    /// Force the next draw to be a full frame (after wake / scene reset).
    fn invalidate(&mut self);
    /// Draw `state` into `fb`; returns the rects that changed.
    fn draw(&mut self, state: &State, fb: &mut Framebuffer) -> Vec<RectPx>;
}
```

- [ ] **Step 5: Run** `cargo test --lib render` — Expected: 3 pass.

- [ ] **Step 6: Commit**

```bash
git add src/
git commit -m "feat: framebuffer, viewport and damage merging"
```

---

### Task 10: Pixel art — sprites and backdrop

**Files:**
- Create: `src/render/pixel/mod.rs` (stub), `src/render/pixel/sprites.rs`, `src/render/pixel/backdrop.rs`
- Modify: `src/render/mod.rs` (add `pub mod pixel;`)

- [ ] **Step 1: Write `src/render/pixel/sprites.rs`**

```rust
/// Physical size of one art pixel.
pub const ART_MM: f64 = 1.5;
/// Leftmost columns that flick in the second swim frame (tail).
pub const TAIL_COLS: usize = 3;

pub struct Sprite {
    pub w: usize,
    pub h: usize,
    pub rows: &'static [&'static str],
    pub palette: &'static [(char, u32)],
}

impl Sprite {
    /// Colour of art pixel (x, y) for swim `frame` (0 or 1); facing right; None = transparent.
    pub fn pixel(&self, x: usize, y: usize, frame: usize) -> Option<u32> {
        let sy = if frame == 1 && x < TAIL_COLS {
            if y == 0 {
                return None;
            }
            y - 1
        } else {
            y
        };
        let ch = self.rows[sy].as_bytes()[x] as char;
        self.palette.iter().find(|(c, _)| *c == ch).map(|(_, col)| *col)
    }
}

const TETRA: [&str; 7] = [
    "....bbbbb...",
    "t.bbbbbbbbb.",
    "ttrrrrrrrrbe",
    "ttrrrrrrrrbb",
    "t.wwwwwwwww.",
    "....wwwww...",
    "............",
];

const CLOWN: [&str; 10] = [
    "......oooo......",
    "....oowwoooo....",
    "o..oooowwoooooo.",
    "oo.ooooowwooooe.",
    "oooooooowwoooooo",
    "oooooooowwoooooo",
    "oo.oooooowwoooo.",
    "o...oooowwooo...",
    ".....ooooooo....",
    "................",
];

const ANGEL: [&str; 13] = [
    "..........yy..........",
    ".........yyyy.........",
    "........yysyyy........",
    "y.....yyyysyyyyy......",
    "yy...yyyyysyyyyyyy....",
    "yyy.yyyyyysyyyyyyyye..",
    "yyyyyyyyyysyyyyyyyyyy.",
    "yyy.yyyyyysyyyyyyyyy..",
    "yy...yyyyysyyyyyyy....",
    "y.....yyyysyyyyy......",
    "........yysyyy........",
    ".........yyyy.........",
    "..........yy..........",
];

/// Indexed by species (see `sim::SPECIES`: len = w × ART_MM).
pub static SPRITES: [Sprite; 3] = [
    Sprite {
        w: 12,
        h: 7,
        rows: &TETRA,
        palette: &[('b', 0x2a7fd4), ('r', 0xe0403a), ('w', 0xf2f2f2), ('e', 0x101010), ('t', 0x8fc4f0)],
    },
    Sprite { w: 16, h: 10, rows: &CLOWN, palette: &[('o', 0xf07a1a), ('w', 0xf7f7f7), ('e', 0x101010)] },
    Sprite { w: 22, h: 13, rows: &ANGEL, palette: &[('y', 0xf2c230), ('s', 0x3050a0), ('e', 0x101010)] },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::SPECIES;

    #[test]
    fn sprites_are_rectangular_and_fully_paletted() {
        for (i, s) in SPRITES.iter().enumerate() {
            assert_eq!(s.rows.len(), s.h, "sprite {i} height");
            for r in s.rows {
                assert_eq!(r.len(), s.w, "sprite {i} row {r:?}");
                for c in r.chars().filter(|&c| c != '.') {
                    assert!(s.palette.iter().any(|(p, _)| *p == c), "sprite {i} char {c}");
                }
            }
            assert_eq!(SPECIES[i].len, s.w as f64 * ART_MM, "species {i} length matches sprite");
        }
    }

    #[test]
    fn tail_frame_shifts_tail_down() {
        let s = &SPRITES[0];
        assert_eq!(s.pixel(0, 0, 1), None);
        assert_eq!(s.pixel(0, 2, 1), s.pixel(0, 1, 0));
        assert_eq!(s.pixel(5, 2, 1), s.pixel(5, 2, 0));
    }
}
```

- [ ] **Step 2: Write `src/render/pixel/backdrop.rs`**

```rust
use super::sprites::ART_MM;
use crate::geom::RectPx;
use crate::render::{Framebuffer, Viewport};
use crate::world::World;

pub const WATER: [u32; 8] = [0x2b8cae, 0x2581a3, 0x1f7697, 0x1a6a8a, 0x155e7c, 0x11526d, 0x0d465e, 0x0a3a4f];
pub const SAND_LIGHT: u32 = 0xe8d39a;
pub const SAND: u32 = 0xd2b77a;
pub const SAND_DARK: u32 = 0xb89b62;
pub const ROCK: u32 = 0x7d7466;
pub const PLANT_A: u32 = 0x2f9e44;
pub const PLANT_B: u32 = 0x268a3a;
pub const PLANT_LEAF: u32 = 0x5cc46a;
pub const BUBBLE: u32 = 0x9fd8f0;
pub const BUBBLE_HI: u32 = 0xffffff;

/// Device pixels per art pixel on this screen (whole number → square, uniform art pixels).
pub fn art_px(vp: &Viewport) -> i32 {
    (ART_MM * vp.ppm_x).round().max(1.0) as i32
}

fn ground_color(depth_mm: f64, gx: i32, gy: i32) -> u32 {
    if depth_mm < 3.0 {
        return SAND_LIGHT;
    }
    let h = (gx as u32).wrapping_mul(73_856_093) ^ (gy as u32).wrapping_mul(19_349_663);
    match h % 7 {
        0 => ROCK,
        1 => SAND_DARK,
        _ => SAND,
    }
}

/// Static per-screen background: banded water gradient + ground below floor(x).
pub fn backdrop(world: &World, vp: &Viewport, art: i32) -> Framebuffer {
    let mut fb = Framebuffer::new(vp.w, vp.h);
    let deepest = world.screens.iter().map(|s| s.visible.bottom()).fold(world.surface, f64::max);
    let half = art as f64 / 2.0;
    let mut by = 0;
    while by < vp.h {
        let mut bx = 0;
        while bx < vp.w {
            let c = vp.to_mm(bx as f64 + half, by as f64 + half);
            let fl = world.floor(c.x);
            let color = if c.y >= fl {
                ground_color(c.y - fl, bx / art, by / art)
            } else {
                let t = ((c.y - world.surface) / (deepest - world.surface)).clamp(0.0, 0.999);
                WATER[(t * WATER.len() as f64) as usize]
            };
            fb.fill_rect(RectPx::new(bx, by, art, art), color);
            bx += art;
        }
        by += art;
    }
    fb
}
```

- [ ] **Step 3: Write stub `src/render/pixel/mod.rs`**

```rust
pub mod backdrop;
pub mod sprites;
```

- [ ] **Step 4: Run** `cargo test --lib pixel` — Expected: 2 pass.

- [ ] **Step 5: Commit**

```bash
git add src/render/
git commit -m "feat: pixel-art sprites and backdrop"
```

---

### Task 11: Pixel renderer with damage tracking

**Files:**
- Modify: `src/render/pixel/mod.rs`, `src/render/mod.rs` (add `make()`)

- [ ] **Step 1: Write the failing equivalence test at the bottom of `src/render/pixel/mod.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::render::{Framebuffer, Renderer, Viewport};
    use crate::sim::Sim;
    use crate::world::World;

    fn tiny() -> World {
        let (m, c) = fixtures::by_name("tiny").unwrap();
        World::build(&m, &c)
    }

    #[test]
    fn incremental_frames_equal_full_redraws() {
        let world = tiny();
        for s in &world.screens {
            let vp = Viewport::new(s, s.px.w, s.px.h);
            let mut inc = PixelRenderer::default();
            inc.prepare(&world, &vp);
            let mut fb = Framebuffer::new(vp.w, vp.h);
            let mut sim = Sim::new(world.clone(), 3, 0);
            for step in 0..240u64 {
                sim.advance_to(step);
                inc.draw(&sim.state, &mut fb);
                if step % 20 == 0 {
                    let mut full = PixelRenderer::default();
                    full.prepare(&world, &vp);
                    let mut ffb = Framebuffer::new(vp.w, vp.h);
                    full.draw(&sim.state, &mut ffb);
                    assert!(fb == ffb, "screen {:?} step {step}: incremental != full", s.px);
                }
            }
        }
    }

    #[test]
    fn first_draw_is_full_then_partial() {
        let world = tiny();
        let s = &world.screens[0];
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        let mut sim = Sim::new(world.clone(), 3, 0);
        assert_eq!(r.draw(&sim.state, &mut fb), vec![fb.bounds()]);
        sim.advance_to(1);
        let d = r.draw(&sim.state, &mut fb);
        assert!(d.iter().all(|x| x.intersect(&fb.bounds()) == Some(*x)));
        r.invalidate();
        assert_eq!(r.draw(&sim.state, &mut fb), vec![fb.bounds()]);
    }
}
```

- [ ] **Step 2: Run** `cargo test --lib pixel` — Expected: FAIL to compile (`PixelRenderer` missing).

- [ ] **Step 3: Implement `PixelRenderer` at the top of `src/render/pixel/mod.rs`**

```rust
pub mod backdrop;
pub mod sprites;

use self::backdrop::{art_px, backdrop, BUBBLE, BUBBLE_HI, PLANT_A, PLANT_B, PLANT_LEAF};
use self::sprites::SPRITES;
use crate::geom::{RectPx, V2};
use crate::render::damage::finalize;
use crate::render::{Framebuffer, Renderer, Viewport};
use crate::sim::{Plant, State};
use crate::world::World;

enum Kind {
    Plant(Vec<(i32, i32, u32)>),
    Bubble { big: bool },
    Fish { species: usize, frame: usize, mirror: bool },
}

struct Item {
    bbox: RectPx,
    dynamic: bool,
    kind: Kind,
}

fn snap(v: f64, art: i32) -> i32 {
    (v / art as f64).floor() as i32 * art
}

#[derive(Default)]
pub struct PixelRenderer {
    vp: Option<Viewport>,
    art: i32,
    backdrop: Option<Framebuffer>,
    prev_dynamic: Vec<RectPx>,
    prev_plants: Vec<RectPx>,
    last_plant_tick: Option<u64>,
    full: bool,
}

impl PixelRenderer {
    fn plant_blocks(&self, state: &State, p: &Plant) -> Vec<(i32, i32, u32)> {
        let vp = self.vp.as_ref().unwrap();
        let art = self.art;
        let n = ((p.height * vp.ppm_y) / art as f64).round().max(1.0) as i32;
        let sway = state.plant_sway(p);
        let (bx, by) = vp.to_px(V2::new(p.x, p.base_y));
        let base_y = snap(by, art);
        let mut out = Vec::new();
        for i in 0..n {
            let f = i as f64 / n as f64;
            let x = snap(bx + sway * p.height * f * f * vp.ppm_x, art);
            let y = base_y - (i + 1) * art;
            out.push((x, y, if (i / 3) % 2 == 0 { PLANT_A } else { PLANT_B }));
            if i % 4 == 2 && i < n - 1 {
                let side = if (i / 4) % 2 == 0 { -art } else { art };
                out.push((x + side, y, PLANT_LEAF));
            }
        }
        out
    }

    fn items(&self, state: &State) -> Vec<Item> {
        let vp = self.vp.as_ref().unwrap();
        let art = self.art;
        let bounds = RectPx::new(0, 0, vp.w, vp.h);
        let mut out = Vec::new();
        for p in &state.plants {
            let blocks = self.plant_blocks(state, p);
            let Some(bbox) = blocks.iter().map(|&(x, y, _)| RectPx::new(x, y, art, art)).reduce(|a, b| a.union(&b)) else {
                continue;
            };
            out.push(Item { bbox, dynamic: false, kind: Kind::Plant(blocks) });
        }
        for b in &state.bubbles {
            let (x, y) = vp.to_px(b.pos);
            let big = b.r >= 1.8;
            let s = if big { 2 * art } else { art };
            let bbox = RectPx::new(snap(x - s as f64 / 2.0, art), snap(y - s as f64 / 2.0, art), s, s);
            out.push(Item { bbox, dynamic: true, kind: Kind::Bubble { big } });
        }
        for (i, f) in state.fish.iter().enumerate() {
            let sp = &SPRITES[f.species as usize];
            let (x, y) = vp.to_px(f.pos);
            let (w, h) = (sp.w as i32 * art, sp.h as i32 * art);
            let bbox = RectPx::new(snap(x - w as f64 / 2.0, art), snap(y - h as f64 / 2.0, art), w, h);
            let frame = ((state.local_step / 6 + i as u64) % 2) as usize;
            out.push(Item {
                bbox,
                dynamic: true,
                kind: Kind::Fish { species: f.species as usize, frame, mirror: f.vel.x < 0.0 },
            });
        }
        out.retain(|it| it.bbox.intersect(&bounds).is_some());
        out
    }

    fn draw_item(&self, fb: &mut Framebuffer, it: &Item, clip: RectPx) {
        let art = self.art;
        let mut put = |r: RectPx, c: u32| {
            if let Some(r) = r.intersect(&clip) {
                fb.fill_rect(r, c);
            }
        };
        match &it.kind {
            Kind::Plant(blocks) => {
                for &(x, y, c) in blocks {
                    put(RectPx::new(x, y, art, art), c);
                }
            }
            Kind::Bubble { big } => {
                put(it.bbox, BUBBLE);
                if *big {
                    put(RectPx::new(it.bbox.x, it.bbox.y, art, art), BUBBLE_HI);
                }
            }
            Kind::Fish { species, frame, mirror } => {
                let sp = &SPRITES[*species];
                for sy in 0..sp.h {
                    for sx in 0..sp.w {
                        let src_x = if *mirror { sp.w - 1 - sx } else { sx };
                        if let Some(c) = sp.pixel(src_x, sy, *frame) {
                            put(RectPx::new(it.bbox.x + sx as i32 * art, it.bbox.y + sy as i32 * art, art, art), c);
                        }
                    }
                }
            }
        }
    }
}

impl Renderer for PixelRenderer {
    fn prepare(&mut self, world: &World, vp: &Viewport) {
        self.art = art_px(vp);
        self.backdrop = Some(backdrop(world, vp, self.art));
        self.vp = Some(vp.clone());
        self.prev_dynamic.clear();
        self.prev_plants.clear();
        self.last_plant_tick = None;
        self.full = true;
    }

    fn invalidate(&mut self) {
        self.full = true;
    }

    fn draw(&mut self, state: &State, fb: &mut Framebuffer) -> Vec<RectPx> {
        let bounds = fb.bounds();
        let items = self.items(state);
        let tick = state.plant_tick();
        let plants_changed = self.last_plant_tick != Some(tick);
        let dyn_boxes: Vec<RectPx> = items.iter().filter(|i| i.dynamic).map(|i| i.bbox).collect();
        let plant_boxes: Vec<RectPx> = items.iter().filter(|i| !i.dynamic).map(|i| i.bbox).collect();
        let mut dirty = Vec::new();
        if self.full {
            dirty.push(bounds);
        } else {
            dirty.extend_from_slice(&self.prev_dynamic);
            dirty.extend_from_slice(&dyn_boxes);
            if plants_changed {
                dirty.extend_from_slice(&self.prev_plants);
                dirty.extend_from_slice(&plant_boxes);
            }
        }
        let dirty = finalize(dirty, bounds);
        let backdrop = self.backdrop.as_ref().expect("prepare() first");
        for r in &dirty {
            fb.copy_rect_from(backdrop, *r);
            for it in &items {
                if let Some(c) = it.bbox.intersect(r) {
                    self.draw_item(fb, it, c);
                }
            }
        }
        self.prev_dynamic = dyn_boxes;
        self.prev_plants = plant_boxes;
        self.last_plant_tick = Some(tick);
        self.full = false;
        dirty
    }
}
```

- [ ] **Step 4: Add `make()` to `src/render/mod.rs`** (after the trait; add `pub mod pixel;` to the module list)

```rust
pub fn make(name: &str) -> Box<dyn Renderer> {
    match name {
        "pixel" => Box::new(pixel::PixelRenderer::default()),
        other => {
            eprintln!("fishlock: renderer '{other}' not available, using pixel");
            Box::new(pixel::PixelRenderer::default())
        }
    }
}
```

- [ ] **Step 5: Run** `cargo test --lib pixel` — Expected: 4 pass. If `incremental_frames_equal_full_redraws` fails, the bug is in damage coverage (an item whose pixels changed but whose old/new bbox was not in `dirty`) — fix the renderer, never the test.

- [ ] **Step 6: Commit**

```bash
git add src/render/
git commit -m "feat: pixel renderer with damage tracking"
```

---

### Task 12: Offscreen tools — PNG output, render-png, state-hash, snapshots

**Files:**
- Create: `src/png_out.rs`, `src/cli.rs`, `tests/cross_process.rs`, `tests/snapshot.rs`
- Modify: `src/lib.rs` (add `pub mod cli;`, `pub mod png_out;`), `src/main.rs`

- [ ] **Step 1: Write `src/png_out.rs`**

```rust
use crate::geom::RectPx;
use crate::render::Framebuffer;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

pub fn write_png(path: &Path, fb: &Framebuffer) -> anyhow::Result<()> {
    let mut enc = png::Encoder::new(BufWriter::new(File::create(path)?), fb.w as u32, fb.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header()?;
    let data: Vec<u8> = fb.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    w.write_image_data(&data)?;
    Ok(())
}

/// All screens at their X root positions, downscaled by `k`.
pub fn overview(frames: &[(RectPx, Framebuffer)], k: i32) -> Framebuffer {
    let w = frames.iter().map(|(r, _)| r.right()).max().unwrap_or(0) / k;
    let h = frames.iter().map(|(r, _)| r.bottom()).max().unwrap_or(0) / k;
    let mut out = Framebuffer::new(w, h);
    out.fill_rect(out.bounds(), 0x202020);
    for (r, fb) in frames {
        for y in 0..fb.h / k {
            for x in 0..fb.w / k {
                let (ox, oy) = (r.x / k + x, r.y / k + y);
                if ox < w && oy < h {
                    out.px[(oy * w + ox) as usize] = fb.get(x * k, y * k);
                }
            }
        }
    }
    out
}
```

- [ ] **Step 2: Write `src/cli.rs`** (only the offscreen commands now; `monitors` and `preview` come in Tasks 13 and 16)

```rust
use crate::config::Config;
use crate::fixtures;
use crate::monitors::MonitorInfo;
use crate::png_out::{overview, write_png};
use crate::render::{self, Framebuffer, Viewport};
use crate::sim::{Sim, STEP_HZ};
use crate::world::World;
use anyhow::{anyhow, Result};
use std::path::PathBuf;

pub const USAGE: &str = "usage:
  fishlock                      (saver mode; needs XSCREENSAVER_WINDOW)
  fishlock monitors             print monitors, EDID keys and a layout.toml draft
  fishlock render-png [--fixture docked|mobile|tiny] [--seed N] [--secs S] [--renderer pixel|calibrate] [--out DIR]
  fishlock state-hash --fixture NAME --seed N --step S
  fishlock preview [--secs N]   fullscreen windows on every monitor (takes over displays)
  fishlock calibrate [--secs N] alignment grid on every monitor (takes over displays)";

pub fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn layout(args: &[String]) -> Result<(Vec<MonitorInfo>, Config)> {
    match opt(args, "--fixture") {
        Some(n) => fixtures::by_name(&n).ok_or_else(|| anyhow!("unknown fixture {n}")),
        None => live_layout(),
    }
}

/// Read-only RandR query of the running X server (replaced in Task 13).
fn live_layout() -> Result<(Vec<MonitorInfo>, Config)> {
    Err(anyhow!("live monitors not implemented yet; pass --fixture"))
}

pub fn render_png(args: &[String]) -> Result<()> {
    let seed: u64 = opt(args, "--seed").map(|s| s.parse()).transpose()?.unwrap_or(7);
    let secs: f64 = opt(args, "--secs").map(|s| s.parse()).transpose()?.unwrap_or(30.0);
    let renderer = opt(args, "--renderer").unwrap_or_else(|| "pixel".into());
    let out = PathBuf::from(opt(args, "--out").unwrap_or_else(|| "target/render".into()));
    let (monitors, cfg) = layout(args)?;
    let world = World::build(&monitors, &cfg);
    let sim = Sim::new(world.clone(), seed, (secs * STEP_HZ as f64) as u64);
    std::fs::create_dir_all(&out)?;
    let mut frames = Vec::new();
    for (i, s) in world.screens.iter().enumerate() {
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = render::make(&renderer);
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(s.px.w, s.px.h);
        r.draw(&sim.state, &mut fb);
        write_png(&out.join(format!("screen{i}.png")), &fb)?;
        frames.push((s.px, fb));
    }
    write_png(&out.join("overview.png"), &overview(&frames, 4))?;
    println!("wrote {} screens + overview.png to {}", frames.len(), out.display());
    Ok(())
}

pub fn state_hash(args: &[String]) -> Result<()> {
    let name = opt(args, "--fixture").ok_or_else(|| anyhow!("--fixture required"))?;
    let (m, c) = fixtures::by_name(&name).ok_or_else(|| anyhow!("unknown fixture {name}"))?;
    let seed: u64 = opt(args, "--seed").ok_or_else(|| anyhow!("--seed required"))?.parse()?;
    let step: u64 = opt(args, "--step").ok_or_else(|| anyhow!("--step required"))?.parse()?;
    println!("{:016x}", Sim::new(World::build(&m, &c), seed, step).state.hash());
    Ok(())
}
```

- [ ] **Step 3: Replace `src/main.rs`**

```rust
use fishlock::cli;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("render-png") => cli::render_png(&args[1..]),
        Some("state-hash") => cli::state_hash(&args[1..]),
        _ => {
            eprintln!("{}", cli::USAGE);
            std::process::exit(2);
        }
    }
}
```

- [ ] **Step 4: Write `tests/cross_process.rs`**

```rust
use std::process::Command;

fn hash(seed: &str, step: &str) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_fishlock"))
        .args(["state-hash", "--fixture", "docked", "--seed", seed, "--step", step])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn two_processes_compute_the_same_state() {
    let a = hash("11", "60000"); // past the first segment boundary
    let b = hash("11", "60000");
    assert_eq!(a, b);
    assert_eq!(a.trim().len(), 16);
    assert_ne!(a, hash("12", "60000"));
}
```

- [ ] **Step 5: Run** `cargo test --test cross_process` — Expected: 1 pass.

- [ ] **Step 6: Render the docked fixture and LOOK at it**

Run: `cargo run --release -- render-png --fixture docked --seed 7 --secs 30 --out target/render-docked`
Expected: `wrote 3 screens + overview.png to target/render-docked`.

Open `target/render-docked/overview.png` and each `screen*.png` with the Read tool (it displays images). Check:
- water gradient on all three; ground strip along the bottom of the left external, the right external beside the laptop, and the laptop bottom; no ground on the right external above the laptop's columns;
- fish visible, right way up, facing their direction; plants rooted on the ground; bubbles.
Fix rendering bugs before continuing. Also render `--renderer pixel --fixture mobile` and check it.

- [ ] **Step 7: Write `tests/snapshot.rs`**

```rust
use fishlock::fixtures;
use fishlock::render::pixel::PixelRenderer;
use fishlock::render::{Framebuffer, Renderer, Viewport};
use fishlock::sim::Sim;
use fishlock::world::World;

#[test]
fn pixel_docked_snapshot() {
    let (m, c) = fixtures::by_name("docked").unwrap();
    let world = World::build(&m, &c);
    let sim = Sim::new(world.clone(), 7, 900);
    let mut got = String::new();
    for s in &world.screens {
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = PixelRenderer::default();
        r.prepare(&world, &vp);
        let mut fb = Framebuffer::new(s.px.w, s.px.h);
        r.draw(&sim.state, &mut fb);
        got.push_str(&format!("{:016x}\n", fb.hash()));
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots/pixel_docked.txt");
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots")).unwrap();
        std::fs::write(path, &got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(path)
        .expect("no snapshot: inspect `render-png --fixture docked --seed 7 --secs 30`, then UPDATE_SNAPSHOTS=1 cargo test --test snapshot");
    assert_eq!(got, want, "pixel output changed; re-inspect PNGs and re-bless if intended");
}
```

- [ ] **Step 8: Bless (only after Step 6 looked right) and verify**

Run: `UPDATE_SNAPSHOTS=1 cargo test --test snapshot && cargo test --test snapshot`
Expected: second run passes.

- [ ] **Step 9: Run the whole suite** — `cargo test` — Expected: all pass (budget test ignored in debug).

- [ ] **Step 10: Commit**

```bash
git add src/ tests/
git commit -m "feat: offscreen render-png, state-hash and pixel snapshots"
```

---

### Task 13: Live monitor query and `monitors` command

**Files:**
- Modify: `src/monitors.rs`, `src/cli.rs`, `src/main.rs`

- [ ] **Step 1: Add the RandR query to `src/monitors.rs`**

```rust
use crate::edid::edid_key;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, Window};

/// Active RandR monitors with EDID keys, sorted by (x, y). Read-only.
pub fn query(conn: &impl Connection, root: Window) -> anyhow::Result<Vec<MonitorInfo>> {
    let edid_atom = conn.intern_atom(false, b"EDID")?.reply()?.atom;
    let reply = conn.randr_get_monitors(root, true)?.reply()?;
    let mut out = Vec::new();
    for m in reply.monitors {
        let mut edid = None;
        if let Some(&output) = m.outputs.first() {
            let p = conn.randr_get_output_property(output, edid_atom, AtomEnum::ANY, 0, 128, false, false)?.reply()?;
            edid = edid_key(&p.data);
        }
        out.push(MonitorInfo {
            x: m.x as i32,
            y: m.y as i32,
            w_px: m.width as i32,
            h_px: m.height as i32,
            w_mm: m.width_in_millimeters as f64,
            h_mm: m.height_in_millimeters as f64,
            edid,
        });
    }
    out.sort_by_key(|m| (m.x, m.y));
    Ok(out)
}
```

- [ ] **Step 2: In `src/cli.rs` add `use x11rb::connection::Connection as _;` to the imports (needed for `conn.setup()`), then replace `live_layout` and add `monitors` + `print_layout`**

```rust
fn live_layout() -> Result<(Vec<MonitorInfo>, Config)> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    Ok((crate::monitors::query(&conn, root)?, Config::load_default()?))
}

pub fn print_layout(monitors: &[MonitorInfo], world: &World) {
    println!("# Monitors (root px, EDID mm, EDID key):");
    let mut sorted = monitors.to_vec();
    sorted.sort_by_key(|m| (m.x, m.y));
    for m in &sorted {
        println!(
            "#   {}x{}+{}+{}  {}x{} mm  {}",
            m.w_px, m.h_px, m.x, m.y, m.w_mm, m.h_mm, m.edid.as_deref().unwrap_or("<no EDID>")
        );
    }
    println!("# Resolved layout; paste into ~/.config/fishlock/layout.toml and edit:");
    for (i, (m, s)) in sorted.iter().zip(&world.screens).enumerate() {
        let rank = sorted[..i].iter().filter(|o| o.edid == m.edid).count();
        let b = [
            s.visible.x - s.outer.x,
            s.outer.right() - s.visible.right(),
            s.visible.y - s.outer.y,
            s.outer.bottom() - s.visible.bottom(),
        ];
        println!("\n[[screen]]");
        match &m.edid {
            Some(k) => println!("match = {{ edid = \"{k}\", x_order = {rank} }}"),
            None => println!("# no EDID: cannot be matched, uses fallback"),
        }
        println!("origin_mm = [{:.1}, {:.1}]", s.visible.x, s.visible.y);
        println!("size_mm = [{:.1}, {:.1}]", s.visible.w, s.visible.h);
        println!("bezel_mm = [{:.1}, {:.1}, {:.1}, {:.1}]", b[0], b[1], b[2], b[3]);
    }
}

pub fn monitors() -> Result<()> {
    let (m, cfg) = live_layout()?;
    print_layout(&m, &World::build(&m, &cfg));
    Ok(())
}
```

- [ ] **Step 3: Add `Some("monitors") => cli::monitors(),` to the match in `src/main.rs`**

- [ ] **Step 4: Run (read-only, allowed)** `cargo run -- monitors`

Expected: 3 monitors when docked; the two externals show the same EDID key; the draft gives `x_order = 0` and `x_order = 1`.

- [ ] **Step 5: Run (offscreen, allowed)** `cargo run --release -- render-png --out target/render-live` and inspect `overview.png`. It uses the live layout with fallback mm, since no config exists yet.

- [ ] **Step 6: Commit**

```bash
git add src/
git commit -m "feat: live randr monitor query and monitors command"
```

---

### Task 14: Power policy

**Files:**
- Create: `src/power.rs`
- Modify: `src/lib.rs` (add `pub mod power;`)

- [ ] **Step 1: Write `src/power.rs` with tests**

```rust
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
}

impl PowerWatch {
    pub fn new() -> PowerWatch {
        let now = Instant::now();
        PowerWatch { ac: true, display: true, next_ac: now, next_dpms: now }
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
        decide(self.ac, self.display)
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

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fishlock-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn decide_table() {
        assert_eq!(decide(true, true), Mode::Full);
        assert_eq!(decide(false, true), Mode::Low);
        assert_eq!(decide(true, false), Mode::Paused);
        assert_eq!(Mode::Full.fps(), 30);
        assert_eq!(Mode::Low.fps(), 10);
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
```

- [ ] **Step 2: Run** `cargo test --lib power` — Expected: 2 pass.

- [ ] **Step 3: Commit**

```bash
git add src/
git commit -m "feat: power mode from ac and dpms state"
```

---

### Task 15: Present (XShm/PutImage) and the saver loop

**Files:**
- Create: `src/present.rs`, `src/saver.rs`
- Modify: `src/lib.rs` (add `pub mod present;`, `pub mod saver;`), `src/main.rs`

- [ ] **Step 1: Write `src/present.rs`** (pure `pick_screen` test included)

```rust
use crate::geom::RectPx;
use crate::render::Framebuffer;
use crate::world::World;
use anyhow::{bail, Result};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::shm::ConnectionExt as _;
use x11rb::protocol::xproto::{ConnectionExt as _, CreateGCAux, Gcontext, ImageFormat, Window};
use x11rb::rust_connection::RustConnection;

/// The saver window, in root coordinates (it is a child of xsecurelock's window).
pub struct Target {
    pub window: Window,
    pub root: Window,
    pub rect: RectPx,
    pub depth: u8,
}

pub fn locate(conn: &RustConnection, window: Window) -> Result<Target> {
    let g = conn.get_geometry(window)?.reply()?;
    let t = conn.translate_coordinates(window, g.root, 0, 0)?.reply()?;
    Ok(Target {
        window,
        root: g.root,
        rect: RectPx::new(t.dst_x as i32, t.dst_y as i32, g.width as i32, g.height as i32),
        depth: g.depth,
    })
}

/// Screen with the largest overlap with the window.
pub fn pick_screen(world: &World, rect: &RectPx) -> Option<usize> {
    world
        .screens
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.px.intersect(rect).map(|r| (r.area(), std::cmp::Reverse(i))))
        .max()
        .map(|(_, std::cmp::Reverse(i))| i)
}

struct Shm {
    seg: u32,
    addr: *mut u8,
}

impl Drop for Shm {
    fn drop(&mut self) {
        unsafe {
            libc::shmdt(self.addr as *const libc::c_void);
        }
    }
}

fn try_shm(conn: &RustConnection, w: i32, h: i32) -> Result<Shm> {
    conn.shm_query_version()?.reply()?;
    let size = w as usize * h as usize * 4;
    let id = unsafe { libc::shmget(libc::IPC_PRIVATE, size, libc::IPC_CREAT | 0o600) };
    if id < 0 {
        bail!("shmget failed");
    }
    let addr = unsafe { libc::shmat(id, std::ptr::null(), 0) };
    if addr as isize == -1 {
        unsafe { libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
        bail!("shmat failed");
    }
    let shm = Shm { seg: conn.generate_id()?, addr: addr as *mut u8 };
    let attached = conn.shm_attach(shm.seg, id as u32, false)?.check();
    // Mark for deletion now; the kernel frees it once both sides detach.
    unsafe { libc::shmctl(id, libc::IPC_RMID, std::ptr::null_mut()) };
    attached?;
    Ok(shm)
}

pub struct Presenter {
    window: Window,
    gc: Gcontext,
    depth: u8,
    w: i32,
    h: i32,
    shm: Option<Shm>,
}

impl Presenter {
    pub fn new(conn: &RustConnection, t: &Target) -> Result<Presenter> {
        let gc = conn.generate_id()?;
        conn.create_gc(gc, t.window, &CreateGCAux::new().graphics_exposures(0))?;
        let shm = match try_shm(conn, t.rect.w, t.rect.h) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("fishlock: XShm unavailable ({e:#}), using PutImage");
                None
            }
        };
        Ok(Presenter { window: t.window, gc, depth: t.depth, w: t.rect.w, h: t.rect.h, shm })
    }

    pub fn push(&mut self, conn: &RustConnection, fb: &Framebuffer, rects: &[RectPx]) -> Result<()> {
        assert_eq!((fb.w, fb.h), (self.w, self.h));
        if let Some(shm) = &self.shm {
            for r in rects {
                for y in r.y..r.bottom() {
                    let start = (y * fb.w + r.x) as usize;
                    let src = &fb.px[start..start + r.w as usize];
                    unsafe {
                        std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, shm.addr.add(start * 4), r.w as usize * 4);
                    }
                }
                conn.shm_put_image(
                    self.window,
                    self.gc,
                    self.w as u16,
                    self.h as u16,
                    r.x as u16,
                    r.y as u16,
                    r.w as u16,
                    r.h as u16,
                    r.x as i16,
                    r.y as i16,
                    self.depth,
                    ImageFormat::Z_PIXMAP.into(),
                    false,
                    shm.seg,
                    0,
                )?;
            }
            // Round trip: the server has read the segment before we overwrite it next frame.
            conn.get_input_focus()?.reply()?;
        } else {
            let max = conn.maximum_request_bytes().saturating_sub(64);
            for r in rects {
                let rows_per = (max / (r.w as usize * 4)).max(1) as i32;
                let mut y0 = r.y;
                while y0 < r.bottom() {
                    let rows = rows_per.min(r.bottom() - y0);
                    let mut data = Vec::with_capacity((r.w * rows * 4) as usize);
                    for y in y0..y0 + rows {
                        let start = (y * fb.w + r.x) as usize;
                        for p in &fb.px[start..start + r.w as usize] {
                            data.extend_from_slice(&p.to_le_bytes());
                        }
                    }
                    conn.put_image(ImageFormat::Z_PIXMAP, self.window, self.gc, r.w as u16, rows as u16, r.x as i16, y0 as i16, 0, self.depth, &data)?;
                    y0 += rows;
                }
            }
            conn.flush()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    #[test]
    fn picks_screen_by_overlap() {
        let (m, c) = fixtures::by_name("docked").unwrap();
        let w = World::build(&m, &c);
        assert_eq!(pick_screen(&w, &RectPx::new(2560, 1440, 2560, 1600)), Some(2));
        assert_eq!(pick_screen(&w, &RectPx::new(0, 0, 2560, 1440)), Some(0));
        assert_eq!(pick_screen(&w, &RectPx::new(0, 2000, 100, 100)), None);
    }
}
```

- [ ] **Step 2: Run** `cargo test --lib present` — Expected: 1 pass. If an x11rb 0.14 signature differs (e.g. `shm_put_image` argument types), adapt the call to the compiler's message; do not change behaviour.

- [ ] **Step 3: Write `src/saver.rs`**

```rust
use crate::config::Config;
use crate::monitors;
use crate::power::{Mode, PowerWatch};
use crate::present::{locate, pick_screen, Presenter};
use crate::render::{self, Framebuffer, Viewport};
use crate::sim::{now_ns, step_index, Sim};
use crate::world::World;
use anyhow::{Context, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as _, EventMask};
use x11rb::protocol::Event;

pub struct Params {
    pub epoch_ns: u64,
    pub seed: u64,
    pub renderer: String,
}

impl Params {
    /// FISHLOCK_EPOCH / FISHLOCK_SEED come from `fishlock-lock`; defaults keep instances in sync anyway.
    pub fn from_env() -> Params {
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.trim().parse::<u64>().ok());
        let renderer = if std::env::var("FISHLOCK_CALIBRATE").as_deref() == Ok("1") {
            "calibrate".to_string()
        } else {
            std::env::var("FISHLOCK_RENDERER").unwrap_or_else(|_| "pixel".into())
        };
        Params { epoch_ns: num("FISHLOCK_EPOCH").unwrap_or(0), seed: num("FISHLOCK_SEED").unwrap_or(0x0F15_410C), renderer }
    }
}

/// Accepts decimal or 0x-prefixed hex window ids.
pub fn parse_window(s: &str) -> Result<u32> {
    let s = s.trim();
    Ok(match s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        Some(h) => u32::from_str_radix(h, 16)?,
        None => s.parse()?,
    })
}

fn sleep_checked(d: Duration, term: &AtomicBool) {
    let end = Instant::now() + d;
    while !term.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now >= end {
            break;
        }
        std::thread::sleep((end - now).min(Duration::from_millis(50)));
    }
}

pub fn run(window: u32) -> Result<()> {
    let term = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, term.clone())?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, term.clone())?;
    // RESET_ON_AUTH_CLOSE is off; ignore SIGUSR1 rather than dying on it.
    signal_hook::flag::register(signal_hook::consts::SIGUSR1, Arc::new(AtomicBool::new(false)))?;

    let params = Params::from_env();
    let (conn, _) = x11rb::connect(None).context("connect to X")?;
    let target = locate(&conn, window)?;
    let monitors = monitors::query(&conn, target.root)?;
    let cfg = Config::load_default().unwrap_or_else(|e| {
        eprintln!("fishlock: bad layout config, using fallback: {e:#}");
        Config::default()
    });
    let world = World::build(&monitors, &cfg);
    let Some(idx) = pick_screen(&world, &target.rect) else {
        eprintln!("fishlock: window matches no monitor; idling");
        while !term.load(Ordering::Relaxed) {
            sleep_checked(Duration::from_secs(1), &term);
        }
        return Ok(());
    };
    let vp = Viewport::new(&world.screens[idx], target.rect.w, target.rect.h);
    let mut renderer = render::make(&params.renderer);
    renderer.prepare(&world, &vp);
    let mut fb = Framebuffer::new(target.rect.w, target.rect.h);
    let mut presenter = Presenter::new(&conn, &target)?;
    // With picom running, xsecurelock's windows live in the composite overlay and are not
    // redirected: covered areas (auth dialog) lose their contents. Repaint fully on expose/map.
    conn.change_window_attributes(
        window,
        &ChangeWindowAttributesAux::new().event_mask(EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY),
    )?;
    conn.flush()?;
    let mut sim = Sim::new(world, params.seed, step_index(params.epoch_ns, now_ns()));
    let mut power = PowerWatch::new();

    while !term.load(Ordering::Relaxed) {
        let frame_start = Instant::now();
        while let Some(ev) = conn.poll_for_event()? {
            if matches!(ev, Event::Expose(_) | Event::MapNotify(_)) {
                renderer.invalidate();
            }
        }
        let mode = power.poll(&conn);
        if mode == Mode::Paused {
            renderer.invalidate();
            sleep_checked(Duration::from_millis(500), &term);
            continue;
        }
        if sim.advance_to(step_index(params.epoch_ns, now_ns())) {
            renderer.invalidate();
        }
        let dirty = renderer.draw(&sim.state, &mut fb);
        if !dirty.is_empty() {
            presenter.push(&conn, &fb, &dirty)?;
        }
        let frame = Duration::from_secs_f64(1.0 / mode.fps() as f64);
        sleep_checked(frame.saturating_sub(frame_start.elapsed()), &term);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_ids_decimal_and_hex() {
        assert_eq!(parse_window("12345").unwrap(), 12345);
        assert_eq!(parse_window("0x3a00001").unwrap(), 0x3a0_0001);
        assert!(parse_window("nope").is_err());
    }
}
```

- [ ] **Step 4: Saver dispatch in `src/main.rs`** — replace the `_ =>` arm with:

```rust
        None => match std::env::var("XSCREENSAVER_WINDOW") {
            Ok(w) => fishlock::saver::run(fishlock::saver::parse_window(&w)?),
            Err(_) => {
                eprintln!("{}", cli::USAGE);
                std::process::exit(2);
            }
        },
        _ => {
            eprintln!("{}", cli::USAGE);
            std::process::exit(2);
        }
```

- [ ] **Step 5: Run** `cargo test` — Expected: all pass.

- [ ] **Step 6: Commit**

```bash
git add src/
git commit -m "feat: xshm presenter and saver main loop"
```

---

### Task 16: Calibrate renderer, preview and calibrate commands (code only)

**Files:**
- Create: `src/render/calibrate.rs`
- Modify: `src/render/mod.rs`, `src/cli.rs`, `src/main.rs`

- [ ] **Step 1: Write `src/render/calibrate.rs` with tests**

```rust
use crate::geom::{RectPx, V2};
use crate::render::{Framebuffer, Renderer, Viewport};
use crate::sim::State;
use crate::world::World;

/// Static grid every 50 mm (bold every 250 mm) in tank coordinates, floor(x) in red.
/// Straight lines that continue across bezels mean the layout is right.
#[derive(Default)]
pub struct CalibrateRenderer {
    frame: Option<Framebuffer>,
    drawn: bool,
}

impl Renderer for CalibrateRenderer {
    fn prepare(&mut self, world: &World, vp: &Viewport) {
        let mut fb = Framebuffer::new(vp.w, vp.h);
        fb.fill_rect(fb.bounds(), 0x101418);
        let cell = |mm: f64| (mm / 50.0).floor() as i64;
        for x in 1..vp.w {
            let (a, b) = (cell(vp.to_mm(x as f64 - 1.0, 0.0).x), cell(vp.to_mm(x as f64, 0.0).x));
            if a != b {
                let bold = b.rem_euclid(5) == 0;
                fb.fill_rect(RectPx::new(x, 0, if bold { 3 } else { 1 }, vp.h), if bold { 0xffffff } else { 0x707070 });
            }
        }
        for y in 1..vp.h {
            let (a, b) = (cell(vp.to_mm(0.0, y as f64 - 1.0).y), cell(vp.to_mm(0.0, y as f64).y));
            if a != b {
                let bold = b.rem_euclid(5) == 0;
                fb.fill_rect(RectPx::new(0, y, vp.w, if bold { 3 } else { 1 }), if bold { 0xffffff } else { 0x707070 });
            }
        }
        for x in 0..vp.w {
            let mm = vp.to_mm(x as f64 + 0.5, 0.0).x;
            let (_, y) = vp.to_px(V2::new(mm, world.floor(mm)));
            fb.fill_rect(RectPx::new(x, y.round() as i32 - 1, 1, 3), 0xff3030);
        }
        self.frame = Some(fb);
        self.drawn = false;
    }

    fn invalidate(&mut self) {
        self.drawn = false;
    }

    fn draw(&mut self, _state: &State, fb: &mut Framebuffer) -> Vec<RectPx> {
        if self.drawn {
            return Vec::new();
        }
        fb.copy_rect_from(self.frame.as_ref().expect("prepare() first"), fb.bounds());
        self.drawn = true;
        vec![fb.bounds()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::sim::Sim;

    #[test]
    fn draws_once_until_invalidated() {
        let (m, c) = fixtures::by_name("tiny").unwrap();
        let world = World::build(&m, &c);
        let s = &world.screens[0];
        let vp = Viewport::new(s, s.px.w, s.px.h);
        let mut r = CalibrateRenderer::default();
        r.prepare(&world, &vp);
        let sim = Sim::new(world.clone(), 1, 0);
        let mut fb = Framebuffer::new(vp.w, vp.h);
        assert_eq!(r.draw(&sim.state, &mut fb).len(), 1);
        assert!(r.draw(&sim.state, &mut fb).is_empty());
        r.invalidate();
        assert_eq!(r.draw(&sim.state, &mut fb).len(), 1);
    }
}
```

- [ ] **Step 2: Register it in `src/render/mod.rs`** — add `pub mod calibrate;` and the match arm `"calibrate" => Box::new(calibrate::CalibrateRenderer::default()),` in `make()`.

- [ ] **Step 3: Run** `cargo test --lib calibrate` — Expected: 1 pass. Then (offscreen, allowed) `cargo run --release -- render-png --fixture docked --renderer calibrate --out target/render-cal` and inspect `screen0.png`..`screen2.png` (not `overview.png`: its 4× downsampling drops the 1-px grid lines): grid lines should line up across screens once the bezel gaps are accounted for, and the red floor line should sit 25 mm above each ground-bearing bottom edge.

- [ ] **Step 4: Add `preview` to `src/cli.rs`**

```rust
/// Fullscreen override-redirect windows per monitor, each driven by a child `fishlock`
/// in saver mode, exactly as xsecurelock would. TAKES OVER THE DISPLAYS: needs the user's go-ahead.
pub fn preview(args: &[String], calibrate: bool) -> Result<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt as _, CreateWindowAux, WindowClass};

    let secs: u64 = opt(args, "--secs").map(|s| s.parse()).transpose()?.unwrap_or(20);
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    let monitors = crate::monitors::query(&conn, root)?;
    let world = World::build(&monitors, &Config::load_default()?);
    if calibrate {
        print_layout(&monitors, &world);
    }
    let epoch = crate::sim::now_ns();
    let seed = epoch ^ 0x9E37_79B9_7F4A_7C15;
    let exe = std::env::current_exe()?;
    let mut wins = Vec::new();
    for s in &world.screens {
        let win = conn.generate_id()?;
        conn.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            win,
            root,
            s.px.x as i16,
            s.px.y as i16,
            s.px.w as u16,
            s.px.h as u16,
            0,
            WindowClass::INPUT_OUTPUT,
            0,
            &CreateWindowAux::new().override_redirect(1).background_pixel(0),
        )?;
        conn.map_window(win)?;
        wins.push(win);
    }
    conn.get_input_focus()?.reply()?;
    let mut kids = Vec::new();
    for &win in &wins {
        let mut cmd = std::process::Command::new(&exe);
        cmd.env("XSCREENSAVER_WINDOW", win.to_string())
            .env("FISHLOCK_EPOCH", epoch.to_string())
            .env("FISHLOCK_SEED", seed.to_string());
        if calibrate {
            cmd.env("FISHLOCK_CALIBRATE", "1");
        }
        kids.push(cmd.spawn()?);
    }
    let term = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGINT, term.clone())?;
    signal_hook::flag::register(signal_hook::consts::SIGTERM, term.clone())?;
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end && !term.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(100));
    }
    for k in &kids {
        unsafe { libc::kill(k.id() as i32, libc::SIGTERM) };
    }
    for k in &mut kids {
        k.wait()?;
    }
    for w in wins {
        conn.destroy_window(w)?;
    }
    conn.flush()?;
    Ok(())
}
```

- [ ] **Step 5: Dispatch in `src/main.rs`** — add:

```rust
        Some("preview") => cli::preview(&args[1..], false),
        Some("calibrate") => cli::preview(&args[1..], true),
```

- [ ] **Step 6: Build and test (do NOT run preview/calibrate)** — `cargo build --release && cargo test` — Expected: all pass.

- [ ] **Step 7: Commit**

```bash
git add src/
git commit -m "feat: calibrate renderer and preview/calibrate commands"
```

---

### Task 17: Wrapper script and install (no lock run)

**Files:**
- Create: `scripts/fishlock-lock`

- [ ] **Step 1: Write `scripts/fishlock-lock`**

```sh
#!/bin/sh
# Lock the screen with xsecurelock, using fishlock as the per-monitor saver.
# Every saver inherits the same epoch and seed, so all monitors show one tank.
set -eu

FISHLOCK_BIN="${FISHLOCK_BIN:-$HOME/.cargo/bin/fishlock}"

on_ac() {
  found=0
  for d in /sys/class/power_supply/*; do
    [ "$(cat "$d/type" 2>/dev/null)" = Mains ] || continue
    found=1
    [ "$(cat "$d/online" 2>/dev/null)" = 1 ] && return 0
  done
  [ "$found" = 0 ]
}

if on_ac; then blank=600; else blank=120; fi

FISHLOCK_EPOCH=$(date +%s%N)
FISHLOCK_SEED=$(od -An -N8 -tu8 /dev/urandom | tr -d ' ')
export FISHLOCK_EPOCH FISHLOCK_SEED
export FISHLOCK_RENDERER="${FISHLOCK_RENDERER:-pixel}"

export XSECURELOCK_SAVER="$FISHLOCK_BIN"
export XSECURELOCK_BLANK_TIMEOUT="$blank"
export XSECURELOCK_BLANK_DPMS_STATE=off
export XSECURELOCK_SAVER_STOP_ON_BLANK=1
export XSECURELOCK_SAVER_RESET_ON_AUTH_CLOSE=0
export XSECURELOCK_AUTH_BACKGROUND_COLOR="#06202e"
export XSECURELOCK_AUTH_FOREGROUND_COLOR="#cfe8f2"
export XSECURELOCK_SHOW_DATETIME=1

# exec (no subshell): xss-lock's --transfer-sleep-lock FD must reach xsecurelock.
exec xsecurelock "$@"
```

- [ ] **Step 2: Syntax-check and install (allowed: installing does not lock)**

```bash
chmod +x scripts/fishlock-lock
sh -n scripts/fishlock-lock
cargo install --path . --locked
install -Dm755 scripts/fishlock-lock "$HOME/.local/bin/fishlock-lock"
"$HOME/.cargo/bin/fishlock" state-hash --fixture docked --seed 1 --step 10
```

Expected: no syntax error; install succeeds; the last command prints a 16-hex-digit hash.

- [ ] **Step 3: Check that xsecurelock accepts an absolute saver path**

Run: `strings /usr/libexec/xsecurelock/saver_multiplex | grep -i -E 'saver|libexec' | head`. If the evidence suggests it only runs helpers by name from `/usr/libexec/xsecurelock`, record that in the Task 18 notes. The fix (needs the user, sudo) is `sudo ln -s ~/.cargo/bin/fishlock /usr/libexec/xsecurelock/saver_fishlock` plus `XSECURELOCK_SAVER=saver_fishlock`.

- [ ] **Step 4: Commit**

```bash
git add scripts/
git commit -m "feat: fishlock-lock wrapper for xsecurelock"
```

---

### Task 18: GATED — layout, live checks, manual lock checklist, rollout

**Stop here and ask the user for the go-ahead.** Every step below takes over the displays or locks the screen. Do each sub-step only after the user says go for it.

- [ ] **Step 1 (allowed, no go-ahead): draft the layout**

Run `fishlock monitors > /tmp/layout-draft.toml` (stdout only). Then ask the user for:
- the bezel widths (left/right/top/bottom, mm) of the externals and the laptop;
- the laptop's horizontal offset under the right external and the vertical gap.

Write `~/.config/fishlock/layout.toml` from the draft with those numbers. Show it to the user before saving.

- [ ] **Step 2 (GO-AHEAD): calibrate** — `fishlock calibrate --secs 30`. The user checks that the grid lines continue straight across bezels. Adjust `origin_mm` / `bezel_mm` and repeat until they line up. If the two externals look swapped, swap their `x_order`.

- [ ] **Step 3 (GO-AHEAD): preview** — `fishlock preview --secs 30`. The user checks:
  - fish cross between screens with a sensible pause behind the bezels;
  - fish are the same physical size on the laptop as on the externals;
  - the ground strips and the trench look right.

- [ ] **Step 4 (GO-AHEAD): manual lock checklist** (spec § Manual lock checklist). Run `~/.local/bin/fishlock-lock`, then from a second machine or a TTY (Ctrl+Alt+F3):
  1. Lock and unlock with the password.
  2. `pkill -KILL -f '\.cargo/bin/fishlock$'` → brief black on the monitors, savers respawn, fish stay in sync, the screen never unlocks.
  3. `pkill -STOP -f ...` → the monitors freeze, still locked; `pkill -CONT -f ...` resumes.
  4. Unplug and replug the dock while locked → savers respawn for the new layout.
  4b. Type a wrong password, then dismiss the auth prompt (Escape / timeout) → the area under the prompt repaints fully (backdrop, not just fish), confirming the Expose handling.
  5. Wait for blank (10 min on AC / 2 min on battery) → displays off; press a key → fish resume within about 0.3 s.
  Record the results (pass/fail plus a note for each) in `docs/manual-checklist.md` and commit it.

- [ ] **Step 5 (GO-AHEAD, separate): rollout** — only if Step 4 fully passed. Edit `~/.config/i3/config` by matching line content (line numbers drift):
  - `bindsym $mod+Escape exec --no-startup-id betterlockscreen -l` becomes `bindsym $mod+Escape exec --no-startup-id ~/.local/bin/fishlock-lock`;
  - `exec --no-startup-id xss-lock --transfer-sleep-lock -- betterlockscreen -w dim` becomes `exec --no-startup-id xss-lock --transfer-sleep-lock -- ~/.local/bin/fishlock-lock`.
  Run `i3 -C -c ~/.config/i3/config`, then `i3-msg reload`. Note that `xss-lock` only picks up the change after an i3 restart or re-login. Tell the user.
