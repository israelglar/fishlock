# fishlock — animated multi-monitor fish-tank lock screen

Date: 2026-11-06
Status: design approved in brainstorming; awaiting spec review

## Goal

Replace the static betterlockscreen/i3lock lock screen with an animated aquarium
that spans all connected monitors as **one continuous physical tank**: fish swim
from one screen to the next, disappearing behind bezels for the right amount of
time, and appear the same physical size on every screen regardless of DPI.

The desktop wallpaper stays static (feh). Only the lock screen changes.

Two renderers — **pixel art** and **smooth vector** — are built on one shared
simulation and benchmarked against each other (CPU, DisplayLinkManager and
Xorg cost, frame time, power) before picking a default.

## Context and constraints

- i3 on X11, picom running. Intel Meteor Lake iGPU, 22 cores.
- Docked layout (autorandr profile `docked`):

  ```
  +-------------------+-------------------+
  | DVI-I-2-2         | DVI-I-1-1         |
  | 2560x1440 597x336mm| 2560x1440 597x336mm|
  | pos 0,0           | pos 2560,0        |
  +-------------------+-------------------+
       (dead zone)    | eDP-1 (laptop)    |
                      | 2560x1600 344x215mm|
                      | 120Hz pos 2560,1440|
                      +-------------------+
  ```

  X screen is 5120x3040; bottom-left 2560x1600 is not covered by any monitor.
- Mobile profile: eDP-1 only, at 0,0.
- Both external monitors are **DisplayLink (evdi)**: every changed pixel is
  compressed on the CPU and sent over USB. Full-screen redraws at high fps are
  expensive; small damage regions are cheap. Rendering must minimise damage.
- DisplayLink connector names are unstable across sessions (`DVI-I-2-2` in one
  profile, `DVI-I-2-3` in another), so monitors must be identified by EDID.
- DPI differs: externals ≈109 dpi, laptop ≈189 dpi.
- i3lock cannot show animation. **xsecurelock** (apt, 1.9.0) supports a
  "saver" program that renders behind its auth prompt; that is the integration
  point.
- Neither xsecurelock nor a Rust toolchain is currently installed.

## Decisions (from brainstorming)

| Topic | Decision |
|---|---|
| Where | Lock screen only; wallpaper stays static |
| Style | Build both pixel-art and vector renderers; compare performance |
| Topology | One continuous tank; dead zone is ground; bezels/gaps are hidden water |
| Power | Animate, blank via DPMS after a timeout, power-aware fps on battery |
| Language | Rust (`x11rb`, `tiny-skia`) |
| Content | Medium: 8–12 fish, 3–4 species, schooling + avoidance, bubbles, swaying plants. No caustics in v1 |
| Integration | xsecurelock, one saver process per monitor, deterministic shared simulation |

## Architecture

```
fishlock-lock  (shell wrapper; invoked by i3 $mod+Escape and by xss-lock)
  export FISHLOCK_EPOCH=<unix time, ns>  FISHLOCK_SEED=<random u64>
  export FISHLOCK_RENDERER=pixel|vector
  export XSECURELOCK_SAVER=<path to fishlock>  + blank/DPMS/auth styling vars
  exec xsecurelock
        └── spawns one `fishlock` per monitor (saver_multiplex), each with
            XSCREENSAVER_WINDOW=<that monitor's window>
```

All saver instances inherit the same epoch and seed, so each independently
computes identical tank state for any wall-clock time. No IPC, no shared files.

**Instances start often, not once.** xsecurelock stops savers on blank
(`XSECURELOCK_SAVER_STOP_ON_BLANK=1`, the default, kept on purpose so a
blanked lock uses no CPU), respawns them on unblank, respawns a crashed one,
and kills/respawns all of them on any monitor change. So "fast-forward from
the epoch to now" happens on every process start and must be cheap:

- Step index = `floor((now - epoch) / dt)`, dt = 1/30 s.
- Budget: one sim step ≤ 5 µs (12 fish, O(n²) boids is ~150 pair checks).
- **Segments bound the fast-forward**: the sim runs in 30-minute segments.
  Segment `k = floor((now - epoch) / 30 min)` starts at `epoch + k·30min`
  from a fresh scene seeded with `hash(seed, k)`. An instance only replays
  from its segment's start: at most 54,000 steps ≈ 0.27 s at the budget,
  regardless of how long the lock has lasted. All instances compute the same
  k, so they stay in sync.
- Cost: a scene change every 30 min of *visible* animation. In practice the
  screen blanks after 10 min (AC) or 2 min (battery), so it is rarely seen.

**Determinism rules for `sim`** (cross-instance sync depends on them): no
`HashMap`/`HashSet` iteration (random per-process hasher), no fast-math, no
threads or parallel reductions, RNG only from the seed (e.g. `ChaCha8Rng`),
same binary for all instances.

### Crate modules

| Module | Responsibility | Depends on |
|---|---|---|
| `world` | Build the physical tank (mm) from RandR monitor geometry + EDID + `layout.toml`: screen rects, bezels, tank polygon, floor(x) ground boundary, surface | x11rb (RandR), config |
| `sim` | Pure deterministic tank: `step(&mut State, dt)` at fixed 30 Hz. Fish (boids: cohesion, alignment, separation, obstacle/wall avoidance), bubbles, plant sway phase | `world` geometry, seed. **No X, no clock, no global RNG** |
| `render::pixel` | Indexed-colour sprite renderer, nearest-neighbour, art-pixel-grid snapping | `sim::State`, viewport |
| `render::vector` | `tiny-skia` paths, gradients, anti-aliasing | `sim::State`, viewport |
| `present` | Read `XSCREENSAVER_WINDOW`, translate its geometry to root coordinates (it is a child of xsecurelock's window, so use `TranslateCoordinates`), match it to a RandR CRTC, upload dirty rects via XShm (fallback `PutImage`). Exit promptly on SIGTERM | x11rb |
| `power` | AC/battery (sysfs) + DPMS state (X DPMS ext) → `Mode::{Full, Low, Paused}` | sysfs, x11rb |
| `bench` | Preview windows + metrics collection + report | all |

Common renderer interface:

```rust
trait Renderer {
    fn prepare(&mut self, world: &World, viewport: &Viewport); // backdrop
    fn draw(&mut self, state: &State, fb: &mut Framebuffer) -> DirtyRects;
}
```

`Viewport` = this monitor's rect in mm + pixel size + px/mm scale.

## World and physical mapping

- Simulation coordinates are millimetres in a single tank frame.
- Each screen has: visible size (mm), physical origin (mm), bezel widths
  (mm: left, right, top, bottom). Physical origin is independent of the X
  layout (e.g. laptop probably centred under the right monitor with a vertical
  gap).
- Config: `~/.config/fishlock/layout.toml`

  ```toml
  [[screen]]
  match = { edid = "<manufacturer model serial>" }
  origin_mm = [0, 0]
  size_mm = [597, 336]     # optional; defaults to EDID size
  bezel_mm = [8, 8, 8, 20] # left, right, top, bottom
  ```

- Monitors matched by EDID (manufacturer/model/serial from the RandR `EDID`
  property), never by connector name. **Tie-break**: the two externals here
  have byte-identical EDIDs (`D27QP`, serial `0x00000001`), so a match entry
  may add `x_order = N` (0-based left-to-right rank among monitors with that
  same EDID, by X root position). Identical EDIDs without `x_order` are
  assigned config entries in left-to-right X order. X order is the only
  signal (autorandr can't tell these two apart either), so after a re-plug
  the X order may not match the desk; `fishlock calibrate` shows it, and the
  fix is swapping `x_order` values or the autorandr layout.
- **Tank shape (general rule, no role names like "left monitor")**: every
  screen's *outer rect* = visible rect grown by its bezels.
  - **Surface** = the highest outer-rect top across all screens.
  - **Seabed** is a height field over x: `seabed(x)` = the lowest outer-rect
    bottom among screens whose outer rect spans x. Where no screen spans x
    (horizontal gaps between screens), `seabed(x)` linearly interpolates
    between the neighbouring columns' values.
  - **Floor (the one solid boundary)**: `floor(x) = seabed(x) - G` at columns
    where the screen whose outer bottom defines `seabed(x)` also shows that
    column (its visible x-range contains x), and `floor(x) = seabed(x)`
    elsewhere. `G` = that screen's bottom bezel + 25 mm, so the ground's top
    edge sits 25 mm above the visible bottom edge. `floor(x)` is used
    everywhere: sim collisions, invariants and renderers.
  - **Water** = everything with x inside the screens' combined x-extent and
    `surface ≤ y < floor(x)` (y grows downward). Fish pass through bezels and
    any part of that region no screen shows, unseen, at normal speed.
  - **Ground** = everything at or below `floor(x)`. Side walls = left and
    right ends of the combined x-extent.
  - On this layout that gives: the left external's bottom edge is a raised
    ledge; the laptop's columns form a deeper trench whose floor is the
    laptop's bottom edge; columns under the right external but beside the
    laptop step back up to that external's bottom (cliff walls either side of
    the trench).
  - **Visible ground**: rendered per column. Wherever ground (`y ≥ floor(x)`)
    falls inside a screen's visible area, that screen draws it (sand + rock
    texture). On this layout: a 25 mm strip along the bottom of the left
    external, the laptop's bottom, and the right external's bottom beside
    the laptop. Plants root on `floor(x)`, and only spawn in columns some
    screen shows (hidden bezel/gap troughs get none).
- All instances build the `World` from the same inputs (RandR + EDID +
  config), so their worlds are identical; a test asserts this from fixtures.
- **Fallbacks**: an unconfigured monitor uses EDID size and zero bezel. Its
  origin = its X root position × one shared scale = the largest mm/px among
  all monitors (lowest DPI), so every screen's mm width ≤ its px width ×
  scale and screens never overlap. Single-monitor (mobile) = tank is that screen alone;
  fish count scales with tank area (clamped to ≥ 4).
- `fishlock calibrate`: draws alignment marks (horizontal lines that should look
  continuous across screens) to tune offsets by eye; prints values to paste
  into the config.

## Rendering

### Shared damage pipeline

1. On process start (which is also what wake and hotplug cause, see
   Architecture): render this monitor's static backdrop (water gradient,
   ground) at native resolution, then push one full frame.
2. Each frame: advance sim to `now`; collect old ∪ new bounding boxes of every
   moving entity overlapping this viewport.
3. In those boxes: restore backdrop, then draw every entity that intersects.
4. Merge rects; push via XShm. If dirty area > ~40 % of the screen, push the
   full frame instead.
5. Plants redraw at 10 Hz; fish/bubbles at the frame rate. Plant sway phase
   is always quantised to the 10 Hz tick, including when a plant is redrawn
   inside a fish's dirty rect, so partial and full redraws agree.

### `render::pixel`

- Sprites as small indexed-colour arrays in source (~16×10 art px), 2–4 swim
  frames, mirrored for direction.
- One art pixel ≈ 1.5 mm, rounded per screen to a whole number of device px
  (6 on the externals ≈ 1.40 mm, 11 on the laptop ≈ 1.47 mm) so every art
  pixel is square and uniform. Sprite positions are computed in mm, then
  snapped to that screen's art-pixel grid.
- Bubbles 1–2 art px.

### `render::vector`

- Fish body = bezier path, gradient fill, tail as sine-displaced path; AA at
  native DPI. Plants = swaying bezier strands. Bubbles = translucent circles
  with highlight.

### Frame scheduling

- Sim steps fixed 30 Hz; render rate depends on power mode. Render uses the
  latest sim state (no interpolation in v1).

## Power

| State | Behaviour |
|---|---|
| AC | 30 fps |
| Battery | 10 fps |
| Blanked by xsecurelock | saver process is stopped (not running); on wake xsecurelock respawns it, it fast-forwards and does one full redraw |
| DPMS off by the X server | saver keeps running but skips rendering until DPMS is on again |

- **Primary blanking = xsecurelock**, set by the wrapper:
  `XSECURELOCK_BLANK_TIMEOUT` (600 s on AC, 120 s on battery, decided at lock
  time), `XSECURELOCK_BLANK_DPMS_STATE=off`,
  `XSECURELOCK_SAVER_STOP_ON_BLANK=1`.
- **Secondary = X server DPMS** (`xset q` shows `Off: 600`, configured outside
  fishlock). The saver polls DPMS every 1 s to cover that path, and AC state
  every 5 s.
- `XSECURELOCK_SAVER_RESET_ON_AUTH_CLOSE` stays off (default); the saver
  ignores SIGUSR1.

## Security and failure behaviour

- The saver is display-only; xsecurelock owns input grabs and authentication.
- If the saver crashes, the screen stays locked; xsecurelock shows black and
  respawns it within ~0.1 s (it watches children at 10 Hz). If the saver
  hangs, the last frame freezes and the screen stays locked. fishlock must
  never be on the authentication path.
- The wrapper keeps `exec xsecurelock` (no subshell) so xss-lock's
  `--transfer-sleep-lock` FD reaches xsecurelock, which closes it only once
  the lock is visible; that is what makes suspend wait for the lock.
- Auth prompt is xsecurelock's `auth_x11`, styled via env vars in the wrapper.

## Testing

### Automated

- **Determinism**: same seed + time → identical state hash; fast-forward to T
  equals continuous stepping to T (continuous stepping also switches to the
  new segment's scene at each 30-min boundary); two separate processes produce the same
  hash; a segment boundary gives the same result in every instance.
- **Fast-forward budget**: one full 30-min segment (54,000 steps) in < 0.5 s
  (release build).
- **Sim invariants** (1 h simulated): no fish at or below floor(x), none outside tank,
  schools remain cohesive.
- **World mapping**: fixtures from the real `docked` and `mobile` profiles →
  expected mm rects and seabed profile; EDID matching including the
  identical-EDID `x_order` tie-break; unconfigured-monitor fallback.
- **Renderers**: golden-image snapshots per renderer; dirty-rect output is
  pixel-identical to a full redraw.
- **Power**: state machine with mocked AC/DPMS inputs.

### Benchmark

- `fishlock preview`: one fullscreen window per monitor using the same saver
  code path (so DisplayLink cost is real).
- `fishlock bench --renderer pixel|vector --power ac|battery --secs 120`
  records: saver CPU %, Xorg CPU %, **`DisplayLinkManager` CPU %** (the
  userspace daemon that does the DisplayLink compression; the main cost
  signal), frame-time p50/p99, pixels pushed/s, and power. Power default is
  the `upower` discharge rate (run on battery); Intel RAPL `energy_uj` is
  root-only here, so it is used only if readable — no udev rule or setcap
  without the user's approval.
- Output: CSV + markdown comparison table.

### Manual lock checklist

- Lock/unlock via xsecurelock works.
- `kill -9` a saver → brief black on that monitor, saver respawns, fish
  continue in sync with the other monitors; screen never unlocks.
- `kill -STOP` a saver → that monitor freezes; screen stays locked;
  `kill -CONT` resumes.
- Hotplug dock while locked → savers respawn for the new layout.
- Blank after timeout; wake on input.

## Delivery phases

1. **Phase 1**: `world` + `sim` + `render::pixel` + `present` + `power` +
   wrapper, working as a real xsecurelock saver; `fishlock preview` and
   `calibrate`.
2. **Phase 2**: `render::vector` + `bench` + comparison report; pick the
   default renderer.

## Rollout

0. **Go-ahead rule (user, 2026-11-06)**: anything that runs while the user
   keeps using the computer is free to run at any time — `cargo test`,
   offscreen renderer snapshots, the fast-forward budget benchmark, offscreen
   per-renderer timing. Anything that needs the screen locked or takes over
   the displays waits for the user's explicit go-ahead: lock runs, the manual
   lock checklist, `fishlock preview`/`calibrate` fullscreen windows, and the
   on-display DisplayLink benchmark.
1. Build and test fishlock without touching the live lock path.
2. Keep betterlockscreen as the active locker until the manual checklist passes.
3. Point `$mod+Escape` and xss-lock at `fishlock-lock`. This also fixes the
   existing bug where xss-lock runs `betterlockscreen -w dim` (sets wallpaper)
   instead of `-l` (locks), so suspend currently does not lock.

## Out of scope (v1)

- Animated desktop wallpaper.
- Caustic light, rare large fish, day/night tint.
- Wayland.
- Interactive fish (reacting to input).
