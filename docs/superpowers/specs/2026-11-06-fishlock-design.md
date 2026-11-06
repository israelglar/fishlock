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
simulation and benchmarked against each other (CPU, Xorg/DisplayLink cost,
frame time, power) before picking a default.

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
| Topology | One continuous tank; dead zone is rock; bezels/gaps are hidden water |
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
A restarted instance fast-forwards from the epoch (8 h at 30 Hz ≈ 864k steps;
target < 1 s).

### Crate modules

| Module | Responsibility | Depends on |
|---|---|---|
| `world` | Build the physical tank (mm) from RandR monitor geometry + EDID + `layout.toml`: screen rects, bezels, tank polygon, rock region, floor/surface | x11rb (RandR), config |
| `sim` | Pure deterministic tank: `step(&mut State, dt)` at fixed 30 Hz. Fish (boids: cohesion, alignment, separation, obstacle/wall avoidance), bubbles, plant sway phase | `world` geometry, seed. **No X, no clock, no global RNG** |
| `render::pixel` | Indexed-colour sprite renderer, nearest-neighbour, art-pixel-grid snapping | `sim::State`, viewport |
| `render::vector` | `tiny-skia` paths, gradients, anti-aliasing | `sim::State`, viewport |
| `present` | Read `XSCREENSAVER_WINDOW`, find which monitor it covers, upload dirty rects via XShm (fallback `PutImage`) | x11rb |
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
  property), never by connector name.
- **Tank shape**: union of the screens' outer (bezel-inclusive) rects, plus the
  gap regions between adjacent screens, forming the L. Everything inside is
  water (fish pass through bezels/gaps unseen, at normal speed).
- **Rock**: the region below the left monitor (the dead zone). The left
  monitor renders a rock ledge along its bottom edge; fish avoid it.
- **Surface**: top edge of the externals; bubbles pop there.
- **Floor**: bottom of the laptop screen — sand, plants rooted there and on the
  ledge.
- **Fallbacks**: an unconfigured monitor uses EDID size, zero bezel, and its X
  position scaled to mm. Single-monitor (mobile) = tank is that screen alone;
  fish count scales with tank area (clamped to ≥ 4).
- `fishlock calibrate`: draws alignment marks (horizontal lines that should look
  continuous across screens) to tune offsets by eye; prints values to paste
  into the config.

## Rendering

### Shared damage pipeline

1. On start (and after wake/hotplug): render this monitor's static backdrop
   (water gradient, rock, sand) at native resolution.
2. Each frame: advance sim to `now`; collect old ∪ new bounding boxes of every
   moving entity overlapping this viewport.
3. In those boxes: restore backdrop, then draw every entity that intersects.
4. Merge rects; push via XShm. If dirty area > ~40 % of the screen, push the
   full frame instead.
5. Plants redraw at 10 Hz; fish/bubbles at the frame rate.

### `render::pixel`

- Sprites as small indexed-colour arrays in source (~16×10 art px), 2–4 swim
  frames, mirrored for direction.
- One art pixel = fixed physical size (~1.5 mm) → ≈6 device px on externals,
  ≈11 on the laptop. Positions snap to the art-pixel grid.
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
| DPMS off / blanked | stop rendering; on wake, fast-forward sim and do one full redraw |

- Blanking uses xsecurelock's built-ins, set by the wrapper:
  `XSECURELOCK_BLANK_TIMEOUT` (600 s on AC, 120 s on battery, decided at lock
  time) and `XSECURELOCK_BLANK_DPMS_STATE=off`.
- Saver polls DPMS state every 1 s and AC state every 5 s.

## Security and failure behaviour

- The saver is display-only; xsecurelock owns input grabs and authentication.
- If the saver crashes, hangs, or fails to start, xsecurelock shows black and
  remains locked. fishlock must never be on the authentication path.
- Auth prompt is xsecurelock's `auth_x11`, styled via env vars in the wrapper.

## Testing

### Automated

- **Determinism**: same seed + time → identical state hash; fast-forward to T
  equals continuous stepping to T.
- **Sim invariants** (1 h simulated): no fish inside rock, none outside tank,
  schools remain cohesive.
- **World mapping**: fixtures from the real `docked` and `mobile` profiles →
  expected mm rects; EDID matching; unconfigured-monitor fallback.
- **Renderers**: golden-image snapshots per renderer; dirty-rect output is
  pixel-identical to a full redraw.
- **Power**: state machine with mocked AC/DPMS inputs.

### Benchmark

- `fishlock preview`: one fullscreen window per monitor using the same saver
  code path (so DisplayLink cost is real).
- `fishlock bench --renderer pixel|vector --power ac|battery --secs 120`
  records: saver CPU %, Xorg CPU % (DisplayLink/evdi cost), frame-time p50/p99,
  pixels pushed/s, package power via Intel RAPL (`/sys/class/powercap`, may need
  read permission) with `upower` discharge rate as fallback.
- Output: CSV + markdown comparison table.

### Manual lock checklist

- Lock/unlock via xsecurelock works.
- `kill -9` the saver → screen stays locked (black).
- Hotplug dock while locked.
- Blank after timeout; wake on input.

## Rollout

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
