//! The nine fish, ported from the rich-tank mockup (`mk`, `el`, `SP`, `SILV`, `spr`). Each species
//! gets four swim frames of colour cells, built once from the sim's `body` / `tail` / `height`, so a
//! sprite can never disagree with the length the sim steers by. Pure arithmetic: every machine
//! draws the same fish.

use super::canvas::{round_half_up, Canvas};
use super::light::{hex, mix, mul, Light, Rgb};
use crate::noise::h2;
use crate::render::Framebuffer;
use crate::sim::residents::cleaner::Phase;
use crate::sim::{Fish, Species, State, DT};
use std::sync::OnceLock;

/// Fastest swimmers beat their tail 1.4 times as often, above this cruise speed (mm/s).
const FAST_MM_S: f64 = 27.0;
/// A fish never squashes thinner than this while it turns.
pub(super) const MIN_SQUASH: f64 = 0.3;
/// Tail spread per swim frame, as a share of `tail`.
const TAIL_SPREAD: [f64; 4] = [1.0, 0.72, 0.45, 0.72];
/// Pectoral fin length (pixels along the diagonal) per swim frame.
const PEC_LEN: [usize; 4] = [3, 4, 3, 2];
const EYE: Rgb = [12.0, 12.0, 20.0];
const EYE_WHITE: Rgb = [245.0, 245.0, 235.0];

/// The mockup's palette `K`.
const W: u32 = 0xf6f4ea;
const K: u32 = 0x1c1c2c;
const BL: u32 = 0x2f6fe0;
const NB: u32 = 0x58d8ff;
const R: u32 = 0xe23c3c;
const O: u32 = 0xf47a1c;
const Y: u32 = 0xf7ce34;
const YD: u32 = 0xdca11e;
const T: u32 = 0x2fb8a8;
const P: u32 = 0xee6fa0;
const TAN: u32 = 0xd9b27a;
const BR: u32 = 0x7c5434;
const SIL: u32 = 0xc9d6dc;
const IND: u32 = 0x2a3fb8;
const G: u32 = 0x58b868;
const DK: u32 = 0x2a2438;

/// What the sim table does not say: how a species is shaded and finned.
struct Look {
    /// Tail height and how deeply it forks (0 = fan).
    th: f64,
    fork: f64,
    tc: Rgb,
    /// Rows of fin room above and below the body.
    fin: usize,
    /// Big eye (2x2 with a pupil) instead of a single dark pixel.
    big: bool,
    /// Eye position: from the nose as a share of body length, and from the middle as a share of half height.
    eu: f64,
    ev: f64,
    pec: Option<Rgb>,
    /// Half height at `u` (0 nose .. 1 tail root), as a share of the body's.
    prof: fn(f64) -> f64,
    /// Body colour at (`u`, `v`).
    col: fn(f64, f64) -> Rgb,
    /// Dorsal / ventral fin colour at (`u`, `v`) outside the body, whose profile there is `p`.
    finf: Option<fn(f64, f64, f64) -> Option<Rgb>>,
    /// Spines, one cell long, all round the body but at the tail.
    spines: usize,
}

/// The mockup's `el`: a rounded profile that is 0 at both ends.
fn el(a: f64, b: f64) -> impl Fn(f64) -> f64 {
    move |u| (std::f64::consts::PI * (u * 0.94 + 0.03).clamp(0.0, 1.0).powf(a)).sin().powf(b)
}

/// One of the mockup's `b(c, w)` bands: a vertical stripe that leans with `v`.
fn band(u: f64, v: f64, c: f64, w: f64) -> bool {
    (u - c - 0.05 * (v * 1.5).cos()).abs() < w
}

fn look(sp: Species) -> Look {
    let base = Look { th: 0.8, fork: 0.6, tc: hex(R), fin: 0, big: false, eu: 0.15, ev: -0.15, pec: None, prof: |u| el(0.75, 0.6)(u), col: |_, _| hex(W), finf: None, spines: 0 };
    match sp {
        Species::Tetra => Look {
            col: |u, v| hex(if v < -0.45 { BL } else if v < 0.05 { NB } else if u > 0.45 { R } else { SIL }),
            ..base
        },
        Species::Silver => Look {
            tc: hex(SIL),
            prof: |u| el(0.8, 0.6)(u),
            col: |_, v| hex(if v < 0.0 { 0x7fb0c8 } else { SIL }),
            ..base
        },
        Species::Clown => Look {
            th: 0.62,
            fork: 0.0,
            tc: hex(O),
            fin: 2,
            big: true,
            eu: 0.2,
            ev: -0.15,
            pec: Some(hex(K)),
            prof: |u| el(0.7, 0.62)(u),
            col: |u, v| {
                if band(u, v, 0.32, 0.062) || band(u, v, 0.62, 0.062) || band(u, v, 0.9, 0.04) {
                    hex(W)
                } else if band(u, v, 0.32, 0.1) || band(u, v, 0.62, 0.1) {
                    hex(K)
                } else {
                    hex(O)
                }
            },
            finf: Some(|u, v, p| {
                let reach = 0.32 * if v < 0.0 || u > 0.55 { 1.0 } else { 0.0 };
                (u > 0.3 && u < 0.85 && v.abs() < p + reach).then(|| hex(if v.abs() > p + 0.16 { K } else { O }))
            }),
            ..base
        },
        Species::Tang => Look {
            th: 0.62,
            fork: 0.55,
            tc: hex(Y),
            fin: 2,
            big: true,
            eu: 0.14,
            ev: -0.25,
            pec: Some(hex(Y)),
            prof: |u| el(0.72, 0.62)(u),
            col: |u, v| {
                let a = ((u - 0.55) / 0.34).hypot((v + 0.12) / 0.62);
                hex(if (a < 1.0 && a > 0.55) || (u > 0.5 && u < 0.9 && (v + 0.2).abs() < 0.26) { K } else { IND })
            },
            finf: Some(|u, v, p| (u > 0.22 && u < 0.92 && v.abs() < p + 0.22).then(|| hex(if v.abs() > p + 0.12 { K } else { IND }))),
            ..base
        },
        Species::Butterfly => Look {
            th: 0.5,
            fork: 0.2,
            tc: hex(Y),
            fin: 3,
            big: true,
            eu: 0.22,
            ev: -0.2,
            prof: |u| if u < 0.14 { 0.16 + u * 0.9 } else { el(0.85, 0.7)(u) },
            col: |u, v| {
                hex(if (u - 0.24 - 0.04 * v).abs() < 0.05 {
                    K
                } else if u > 0.9 {
                    W
                } else if ((u + v * 0.12) * 14.0).floor() as i64 % 3 == 0 {
                    YD
                } else {
                    Y
                })
            },
            finf: Some(|u, v, p| (u > 0.4 && u < 0.98 && v.abs() < p + 0.42 * ((u - 0.4) * 5.0).sin()).then(|| hex(YD))),
            ..base
        },
        Species::Idol => Look {
            th: 0.42,
            fork: 0.1,
            tc: hex(K),
            fin: 9,
            big: true,
            eu: 0.22,
            ev: -0.15,
            prof: |u| if u < 0.16 { 0.14 + u * 0.9 } else { el(0.8, 0.75)(u) },
            col: |u, _| hex(if u < 0.12 { O } else if (u > 0.16 && u < 0.36) || (u > 0.68 && u < 0.86) { K } else if u > 0.5 { Y } else { W }),
            finf: Some(|u, v, p| {
                // The long dorsal streamer sweeps back as it rises.
                let c = 0.44 + (-v - 0.7).max(0.0).powf(1.5) * 0.42;
                if v < 0.0 && (u - c).abs() < 0.10 * (2.2 + v) * 0.9 && v > -2.1 {
                    return Some(hex(W));
                }
                (v > 0.0 && v < p + 0.35 && u > 0.5 && u < 0.85).then(|| hex(K))
            }),
            ..base
        },
        Species::Parrot => Look {
            th: 0.75,
            fork: 0.45,
            tc: hex(P),
            fin: 2,
            big: true,
            eu: 0.16,
            ev: -0.2,
            pec: Some(hex(Y)),
            prof: |u| el(0.72, 0.5)(u),
            col: |u, v| {
                hex(if u < 0.06 {
                    SIL
                } else if u < 0.26 && (v - 0.1 + u).abs() < 0.16 {
                    P
                } else if v > 0.5 {
                    P
                } else if ((u * 29.0).floor() as i64 + (v * 6.0).floor() as i64 * 2) % 4 == 0 {
                    G
                } else {
                    T
                })
            },
            finf: Some(|u, v, p| (u > 0.25 && u < 0.9 && v.abs() < p + 0.28).then(|| hex(if v.abs() > p + 0.14 { BL } else { P }))),
            ..base
        },
        Species::Puffer => Look {
            th: 0.35,
            fork: 0.0,
            tc: hex(YD),
            big: true,
            eu: 0.22,
            ev: -0.3,
            pec: Some(hex(YD)),
            prof: |u| el(0.7, 0.5)(u),
            col: |u, v| hex(if v > 0.3 { W } else if h2(u * 8.0, v * 4.0 + 9.0) > 0.68 { BR } else { TAN }),
            ..base
        },
        Species::Angler => Look {
            th: 0.4,
            fork: 0.2,
            tc: hex(0x5a3f62),
            fin: 2,
            big: true,
            eu: 0.22,
            ev: -0.35,
            pec: Some(hex(0x6f4d74)),
            prof: |u| el(0.6, 0.5)(u),
            col: |u, v| {
                // The teeth: a pale and dark comb along the lower jaw.
                if (v - 0.22 - u * 0.5).abs() < 0.13 && u < 0.34 {
                    return hex(if (u * 24.0).floor() as i64 % 2 != 0 { W } else { DK });
                }
                hex(if h2(u * 9.0, v * 5.0) > 0.75 { 0x6b4a72 } else { 0x4a3454 })
            },
            finf: Some(|u, v, p| (u > 0.5 && u < 0.9 && v.abs() < p + 0.25).then(|| hex(0x5a3f62))),
            ..base
        },
    }
}

/// One swim frame, facing right: `None` is water.
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    cells: Vec<Option<Rgb>>,
}

impl Sprite {
    pub fn at(&self, x: usize, y: usize) -> Option<Rgb> {
        if x < self.w && y < self.h { self.cells[y * self.w + x] } else { None }
    }
    fn set(&mut self, x: i64, y: i64, c: Rgb) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.cells[y as usize * self.w + x as usize] = Some(c);
        }
    }
}

/// Shade of an adult's edge cells.
const RIM: f32 = 0.62;
/// A baby's size, as a share of its parent's.
const BABY_SCALE: f64 = 0.45;
/// Its rim, softer than an adult's: at a few rows high the full shade would swallow the body.
const BABY_RIM: f32 = 0.8;

/// A species as a baby: the pectoral fin would cover it and the fine markings turn to noise, so only the broad ones stay.
fn baby_look(sp: Species) -> Look {
    let grown = Look { pec: None, ..look(sp) };
    match sp {
        Species::Tang => Look {
            col: |u, v| hex(if u > 0.36 && u < 0.9 && (v + 0.15).abs() < 0.45 { K } else { IND }),
            ..grown
        },
        // Snout, one dark bar through the eye, plain yellow.
        Species::Butterfly => Look {
            eu: 0.35,
            prof: |u| if u < 0.14 { 0.2 + u * 0.9 } else { el(0.85, 0.7)(u) },
            col: |u, _| hex(if (u - 0.24).abs() < 0.05 { K } else { Y }),
            ..grown
        },
        // The streamer is a short pennant, wide enough that its cells stay joined.
        Species::Idol => Look {
            fork: 0.0,
            finf: Some(|u, v, p| {
                if v < 0.0 && v > -1.9 && (u - 0.4 + (v + 0.9) * 0.35).abs() < 0.1 {
                    return Some(hex(W));
                }
                (v > 0.0 && v < p + 0.35 && u > 0.5 && u < 0.85).then(|| hex(K))
            }),
            ..grown
        },
        Species::Parrot => Look {
            col: |u, v| hex(if u < 0.06 { SIL } else if v > 0.5 || (u < 0.26 && v > 0.0) { P } else { T }),
            ..grown
        },
        _ => grown,
    }
}

/// Body length and height of a species and its tail, art px: `build`'s measures.
fn measures(sp: Species) -> [f64; 3] {
    let spec = sp.spec();
    [spec.body, spec.tail, spec.height]
}

/// The pufferfish's puffed sizes, half and round, as `measures`. Each is an even number of rows higher than the one
/// before, so the fish swells evenly about its middle row.
const PUFFED: [[f64; 3]; 2] = [[18.0, 4.0, 17.0], [20.0, 4.0, 21.0]];
/// A ball stays wider than this while it turns, by puffed size.
const PUFFED_SQUASH: [f64; 2] = [0.6, 0.8];

/// The pufferfish at `PUFFED[i]`: the belly swells out white under a brown back; tail, fin and eye stay as small as they are.
fn puffed_look(i: usize) -> Look {
    let normal = look(Species::Puffer);
    let th = normal.th * Species::Puffer.spec().height / PUFFED[i][2];
    match i {
        0 => Look {
            th,
            prof: |u| el(0.8, 0.5)(u),
            col: |u, v| hex(if v > 0.14 { W } else if h2(u * 8.0, v * 5.0 + 9.0) > 0.68 { BR } else { TAN }),
            ..normal
        },
        _ => Look {
            th,
            prof: |u| (1.0 - ((2.0 * u - 1.0) * 0.96).powi(2)).max(0.0).sqrt(),
            col: |u, v| hex(if v > 0.0 { W } else if h2(u * 9.0, v * 6.0 + 9.0) > 0.68 { BR } else { TAN }),
            spines: 16,
            ..normal
        },
    }
}

/// The mockup's `mk`: four frames of a fish of these `measures`, `scale` times its size, its edge shaded `rim`.
fn build(measures: [f64; 3], look: Look, scale: f64, rim: f32) -> [Sprite; 4] {
    let [l, tail, hh] = measures.map(|v| round_half_up(v * scale));
    // Room for the spines, the same on every side.
    let room = usize::from(look.spines > 0);
    let h = (hh + round_half_up(look.fin as f64 * scale) * 2.0 + 2.0) as usize + 2 * room;
    let w = (l + tail).ceil() as usize + 2 + 2 * room;
    // The column of the nose.
    let nose = w - 1 - room;
    std::array::from_fn(|f| {
        let tl = tail * TAIL_SPREAD[f];
        let mut s = Sprite { w, h, cells: vec![None; w * h] };
        for y in 0..h {
            for x in 0..w {
                let u = (nose as f64 - x as f64) / l;
                let v = (y as f64 - h as f64 / 2.0 + 0.5) / (hh / 2.0);
                let mut c = None;
                if (0.0..=1.0).contains(&u) {
                    let p = (look.prof)(u);
                    if v.abs() <= p {
                        let col = (look.col)(u, v);
                        let edge = v.abs() + 2.0 / hh > p || u < 0.8 / l;
                        c = Some(if edge {
                            mul(col, rim)
                        } else if v < -0.30 * p {
                            mix(col, [255.0; 3], 0.2)
                        } else if v > 0.45 * p {
                            mul(col, 0.86)
                        } else {
                            col
                        });
                    } else if let Some(finf) = look.finf {
                        c = finf(u, v, p);
                    }
                }
                if c.is_none() {
                    let tu = (u * l - l * 0.93) / (tl + l * 0.07);
                    if tu > 0.0 && tu <= 1.0 {
                        let hw = look.th * (0.22 + 0.78 * tu);
                        let notch = look.fork * tu * tu;
                        let gap = if tu > 0.55 { notch * hw } else { 0.0 };
                        // A baby's tail is a few rows high: without its middle one it would fall apart.
                        if v.abs() < hw && (v.abs() > gap || (scale < 1.0 && v.abs() == gap)) {
                            c = Some(if v.abs() > hw - 0.2 {
                                mul(look.tc, 0.7)
                            } else if y & 1 == 1 && tu > 0.4 {
                                mul(look.tc, 0.88)
                            } else {
                                look.tc
                            });
                        }
                    }
                }
                s.cells[y * w + x] = c;
            }
        }
        add_spines(&mut s, look.spines, nose as f64 - l / 2.0);
        let ex = nose as i64 - round_half_up(l * look.eu) as i64;
        let ey = round_half_up(h as f64 / 2.0 - 0.5 + look.ev * hh / 2.0) as i64;
        if look.big {
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                s.set(ex + a, ey + b, EYE_WHITE);
            }
            s.set(ex + 1, ey, EYE);
            s.set(ex + 1, ey + 1, EYE);
        } else {
            s.set(ex, ey, EYE);
        }
        if let Some(pec) = look.pec {
            let px = nose as i64 - round_half_up(l * 0.36) as i64;
            let py = round_half_up(h as f64 / 2.0 + hh * 0.08) as i64;
            for i in 0..PEC_LEN[f] as i64 {
                for j in 0..=i {
                    // The pectoral fin only recolours the body it lies on.
                    if px - i >= 0 && py + j >= 0 && s.at((px - i) as usize, (py + j) as usize).is_some() {
                        s.set(px - i, py + j, pec);
                    }
                }
            }
        }
        s
    })
}

/// Sets `n` spines around the body, whose middle is at column `cx` of `s`: each a cell straight or diagonally outward
/// of the last body cell on its ray.
fn add_spines(s: &mut Sprite, n: usize, cx: f64) {
    let cy = (s.h as f64 - 1.0) / 2.0;
    let mut tips = Vec::with_capacity(n);
    for i in 0..n {
        let (dy, dx) = ((i as f64 + 0.5) / n as f64 * std::f64::consts::TAU).sin_cos();
        // None in the way of the tail.
        if dx < -0.9 {
            continue;
        }
        let on_ray = |k: usize| (round_half_up(cx + dx * k as f64 * 0.5) as i64, round_half_up(cy + dy * k as f64 * 0.5) as i64);
        let body = |&(x, y): &(i64, i64)| x >= 0 && y >= 0 && s.at(x as usize, y as usize).is_some();
        if let Some((x, y)) = (0..2 * s.w).map(on_ray).take_while(body).last() {
            let tip = (x + round_half_up(dx) as i64, y + round_half_up(dy) as i64);
            if !body(&tip) {
                tips.push((tip, if dy > 0.1 { hex(TAN) } else { hex(BR) }));
            }
        }
    }
    for ((x, y), col) in tips {
        s.set(x, y, col);
    }
}

/// Every species' four frames, built on first use.
fn atlas() -> &'static [[Sprite; 4]] {
    static ATLAS: OnceLock<Vec<[Sprite; 4]>> = OnceLock::new();
    ATLAS.get_or_init(|| Species::ALL.iter().map(|&s| build(measures(s), look(s), 1.0, RIM)).collect())
}

/// The same frames for every species' young.
fn baby_atlas() -> &'static [[Sprite; 4]] {
    static ATLAS: OnceLock<Vec<[Sprite; 4]>> = OnceLock::new();
    ATLAS.get_or_init(|| Species::ALL.iter().map(|&s| build(measures(s), baby_look(s), BABY_SCALE, BABY_RIM)).collect())
}

/// The pufferfish's frames at each of the `PUFFED` sizes.
fn puffed_atlas() -> &'static [[Sprite; 4]; 2] {
    static ATLAS: OnceLock<[[Sprite; 4]; 2]> = OnceLock::new();
    ATLAS.get_or_init(|| std::array::from_fn(|i| build(PUFFED[i], puffed_look(i), 1.0, RIM)))
}

pub fn frames(sp: Species) -> &'static [Sprite; 4] {
    &atlas()[sp as usize]
}

pub(super) fn baby_frames(sp: Species) -> &'static [Sprite; 4] {
    &baby_atlas()[sp as usize]
}

/// Tail beat of a heart's fish while they hold their points, as a share of the usual (spec 3.4: tails beat slowly).
/// Exactly 1/3: the hold's 5 s then lag 20 frames at 1x and 28 at 1.4x, whole 4-frame cycles, so the frame does not
/// jump when the hold ends and the fish's clock is the state's again. Not a knob.
const HOLD_BEAT: f64 = 1.0 / 3.0;

/// The clock fish `i` beat its tail by `lag` steps ago: that step's time, slowed from the hold's start for a heart's fish while
/// they hold, and from its arrival for the cleaner station's host (continuous at that instant). Both holds are whole
/// seconds, and a 1x beat (every host species) ends on the right frame after any of them.
pub(super) fn beat_time(state: &State, i: usize, lag: u64) -> f64 {
    let step = state.local_step.saturating_sub(lag);
    let time = step as f64 * DT;
    let heart = state.heart.as_ref().filter(|h| h.holding(step) && h.has(i)).map(|h| h.hold_start());
    let cleaned = state.cleaning.as_ref().filter(|r| r.host == i).and_then(|r| match r.phase(step) {
        Phase::Hold(k) => Some(step - k),
        _ => None,
    });
    match heart.or(cleaned) {
        Some(from) => {
            let t0 = from as f64 * DT;
            t0 + (time - t0) * HOLD_BEAT
        }
        None => time,
    }
}

/// Swim frame at `time` seconds: the mockup's 6 Hz beat from the fish's own offset, 1.4x for fast species.
fn frame_no(f: &Fish, time: f64) -> usize {
    let rate = if f.species.spec().speed > FAST_MM_S { 1.4 } else { 1.0 };
    (((time * 6.0 + f.phase) * rate).floor() as i64 & 3) as usize
}

/// Calls `put(x, y, colour)` for every cell of `s` drawn `k` wide (squashed, mirrored when `mirror`)
/// with its top-left corner at `(x0, y0)`, the mockup's `spr`.
fn blit(s: &Sprite, k: f64, mirror: bool, x0: i32, y0: i32, mut put: impl FnMut(i32, i32, Rgb)) {
    let w = round_half_up(s.w as f64 * k) as usize;
    for y in 0..s.h {
        for x in 0..w {
            let sx = ((x as f64 + 0.5) / k).floor() as usize;
            let sx = if mirror { (s.w - 1).wrapping_sub(sx) } else { sx };
            if let Some(c) = s.at(sx, y) {
                put(x0 + x as i32, y0 + y as i32, c);
            }
        }
    }
}

/// The frames of `f` while it is `fear` (0..=1) afraid, and how thin they may squash: a pufferfish puffs up in two
/// steps, everything else stays as it is.
fn sized(f: &Fish, fear: f64) -> (&'static [Sprite; 4], f64) {
    match ((fear * 2.0).round() as usize).min(PUFFED.len()).checked_sub(1) {
        Some(i) if f.species == Species::Puffer => (&puffed_atlas()[i], PUFFED_SQUASH[i]),
        _ => (frames(f.species), MIN_SQUASH),
    }
}

/// Draws `f`, `fear` (0..=1) afraid, into `c` with its centre at cell (`cx`, `cy`), in front of everything.
/// `depth(row)` is the water depth 0..1 a cell row sits at.
#[allow(clippy::too_many_arguments)]
pub fn draw(c: &mut Canvas, f: &Fish, fear: f64, time: f64, cx: f64, cy: f64, light: &Light, depth: &dyn Fn(i32) -> f64) {
    stamp(c, sized(f, fear), f, time, cx, cy, light, depth);
}

/// `draw` for a baby: `f` holds its species, facing and phase.
pub(super) fn draw_baby(c: &mut Canvas, f: &Fish, time: f64, cx: f64, cy: f64, light: &Light, depth: &dyn Fn(i32) -> f64) {
    stamp(c, (baby_frames(f.species), MIN_SQUASH), f, time, cx, cy, light, depth);
}

#[allow(clippy::too_many_arguments)]
fn stamp(c: &mut Canvas, (frames, thinnest): (&[Sprite; 4], f64), f: &Fish, time: f64, cx: f64, cy: f64, light: &Light, depth: &dyn Fn(i32) -> f64) {
    let s = &frames[frame_no(f, time)];
    let k = f.facing.abs().min(1.0).max(thinnest);
    let w = round_half_up(s.w as f64 * k);
    // Clamped so a stray position cannot overflow the cell arithmetic.
    let cell = |v: f64| v.clamp(-1.0e6, 1.0e6) as i32;
    let (x0, y0) = (cell(round_half_up(cx - w / 2.0)), cell(round_half_up(cy - s.h as f64 / 2.0)));
    blit(s, k, f.facing < 0.0, x0, y0, |x, y, col| c.put(x, y, light.lit(col, depth(y), 0.0)));
}

/// Cell of the contact sheet, art px, and the facings it shows.
const SHEET_CELL: i32 = 40;
const SHEET_FACINGS: [f64; 3] = [1.0, 0.45, -1.0];
const SHEET_SCALE: i32 = 8;
const SHEET_WATER: u32 = 0x2596bd;

/// Contact sheet: a row per species and one per puffed size of the pufferfish, four swim frames at each of three facings, 8x, on mid-water
/// blue and without the light, so the colours are the sprites' own.
pub fn sheet() -> Framebuffer {
    let puffed = puffed_atlas().iter().zip(PUFFED_SQUASH);
    let lines: Vec<(&[Sprite; 4], f64)> = Species::ALL.iter().map(|&sp| (frames(sp), MIN_SQUASH)).chain(puffed).collect();
    let (cols, rows) = (4 * SHEET_FACINGS.len() as i32, lines.len() as i32);
    let mut c = Canvas::new(cols * SHEET_CELL, rows * SHEET_CELL);
    for y in 0..c.h {
        for x in 0..c.w {
            c.put(x, y, hex(SHEET_WATER));
        }
    }
    for (r, &(frames, thinnest)) in lines.iter().enumerate() {
        for (j, &facing) in SHEET_FACINGS.iter().enumerate() {
            for (i, s) in frames.iter().enumerate() {
                let col = (j * 4 + i) as i32;
                let k = f64::max(facing.abs(), thinnest);
                blit(s, k, facing < 0.0, col * SHEET_CELL + 2, r as i32 * SHEET_CELL + 4, |x, y, rgb| c.put(x, y, rgb));
            }
        }
    }
    let mut fb = Framebuffer::new(c.w * SHEET_SCALE, c.h * SHEET_SCALE);
    c.upscale(crate::geom::RectPx::new(0, 0, c.w, c.h), SHEET_SCALE, &mut fb);
    fb
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::V2;

    fn fish(sp: Species, facing: f64) -> Fish {
        Fish { facing, ..Fish::new(sp, V2::ZERO, V2::new(facing, 0.0)) }
    }

    fn light() -> Light {
        Light::at(12.0)
    }

    /// Cells of `c` that differ from an empty canvas drawn with `fill`.
    fn painted(c: &Canvas) -> Vec<(i32, i32)> {
        (0..c.h).flat_map(|y| (0..c.w).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != 0).collect()
    }

    #[test]
    fn frame_size_matches_the_species_length() {
        for sp in Species::ALL {
            for s in frames(sp) {
                let mm = (s.w as f64 - 2.0) * crate::world::ART_MM;
                assert!((mm - sp.spec().len()).abs() < 1.5, "{sp:?}: {mm} vs {}", sp.spec().len());
                let fin = (s.h as f64 - sp.spec().height - 2.0) / 2.0;
                assert!(fin >= 0.0 && fin.fract() == 0.0, "{sp:?} height {}", s.h);
            }
        }
    }

    #[test]
    fn every_frame_has_the_eye_pixel_and_some_body() {
        for sp in Species::ALL {
            for (i, s) in frames(sp).iter().enumerate() {
                let cells: Vec<Rgb> = (0..s.h).flat_map(|y| (0..s.w).map(move |x| (x, y))).filter_map(|(x, y)| s.at(x, y)).collect();
                assert!(cells.contains(&EYE), "{sp:?} frame {i}: no eye");
                assert!(cells.len() > 20, "{sp:?} frame {i}: only {} cells", cells.len());
            }
        }
    }

    #[test]
    fn babies_are_at_least_seven_cells_long_and_smaller_than_their_parents() {
        for sp in [Species::Tang, Species::Butterfly, Species::Idol, Species::Parrot, Species::Puffer] {
            for (i, (baby, grown)) in baby_frames(sp).iter().zip(frames(sp)).enumerate() {
                let size = |s: &Sprite| {
                    let cells: Vec<(usize, usize)> = (0..s.h).flat_map(|y| (0..s.w).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y).is_some()).collect();
                    let span = |v: Vec<usize>| v.iter().max().unwrap() - v.iter().min().unwrap() + 1;
                    (span(cells.iter().map(|c| c.0).collect()), span(cells.iter().map(|c| c.1).collect()))
                };
                let ((w, h), (pw, ph)) = (size(baby), size(grown));
                assert!(w >= 7 && w * 10 <= pw * 6 && h * 10 <= ph * 6, "{sp:?} frame {i}: {w} x {h} against {pw} x {ph}");
            }
        }
    }

    #[test]
    fn swim_frames_differ_in_the_tail() {
        for sp in Species::ALL {
            let f = frames(sp);
            let same = |a: &Sprite, b: &Sprite| (0..a.h).all(|y| (0..a.w).all(|x| a.at(x, y) == b.at(x, y)));
            assert!(!same(&f[0], &f[1]) && !same(&f[0], &f[2]) && !same(&f[1], &f[2]), "{sp:?}");
        }
    }

    /// Draws species `sp` at facing `fc` centred on (cx, cy) of a w x h canvas.
    fn render(sp: Species, fc: f64, (w, h): (i32, i32), (cx, cy): (f64, f64)) -> Canvas {
        let mut c = Canvas::new(w, h);
        draw(&mut c, &fish(sp, fc), 0.0, 0.0, cx, cy, &light(), &|_| 0.5);
        c
    }

    #[test]
    fn squashed_and_mirrored_draws_stay_in_the_expected_box() {
        for sp in Species::ALL {
            let s = &frames(sp)[0];
            for fc in [-1.0, -0.45, 0.0, 0.45, 1.0] {
                let c = render(sp, fc, (100, 100), (50.0, 50.0));
                let pts = painted(&c);
                assert!(!pts.is_empty(), "{sp:?} facing {fc}: nothing drawn");
                let k = f64::max(fc.abs(), 0.3);
                let w = (s.w as f64 * k + 0.5).floor() as i32;
                let x0 = (50.0 - w as f64 / 2.0 + 0.5).floor() as i32;
                let y0 = (50.0 - s.h as f64 / 2.0 + 0.5).floor() as i32;
                for (x, y) in pts {
                    assert!((x0..x0 + w).contains(&x) && (y0..y0 + s.h as i32).contains(&y), "{sp:?} facing {fc}: ({x},{y}) outside {x0}+{w}, {y0}+{}", s.h);
                }
            }
        }
    }

    #[test]
    fn squash_narrows_the_fish() {
        let width = |fc| {
            let pts = painted(&render(Species::Parrot, fc, (100, 100), (50.0, 50.0)));
            pts.iter().map(|p| p.0).max().unwrap() - pts.iter().map(|p| p.0).min().unwrap()
        };
        assert!(width(0.45) < width(1.0) * 6 / 10, "{} vs {}", width(0.45), width(1.0));
        assert_eq!(width(0.0), width(0.3), "facing 0 squashes no thinner than the minimum");
    }

    #[test]
    fn mirrored_draw_is_the_exact_mirror_image() {
        for sp in Species::ALL {
            let (a, b) = (render(sp, 1.0, (100, 100), (50.0, 50.0)), render(sp, -1.0, (100, 100), (50.0, 50.0)));
            let s = &frames(sp)[0];
            let x0 = (50.0 - s.w as f64 / 2.0 + 0.5).floor() as i32;
            for y in 0..100 {
                for x in 0..s.w as i32 {
                    assert_eq!(a.get(x0 + x, y), b.get(x0 + s.w as i32 - 1 - x, y), "{sp:?} ({x},{y})");
                }
            }
        }
    }

    #[test]
    fn fish_over_every_canvas_edge_do_not_panic() {
        for sp in Species::ALL {
            for fc in [-1.0, 0.0, 1.0] {
                for (cx, cy) in [(0.0, 20.0), (40.0, 20.0), (20.0, 0.0), (20.0, 40.0), (-30.0, -30.0), (80.0, 80.0), (f64::NAN, 5.0), (1.0e12, -1.0e12)] {
                    let mut c = render(sp, fc, (40, 40), (cx, cy));
                    let _ = &mut c;
                }
            }
        }
        // A fish half off the left edge still shows its right half.
        assert!(!painted(&render(Species::Parrot, 1.0, (40, 40), (0.0, 20.0))).is_empty());
    }

    #[test]
    fn fish_are_drawn_over_near_terrain() {
        let mut c = Canvas::new(60, 60);
        for y in 0..60 {
            for x in 0..60 {
                c.put_near(x, y, hex(0x222222));
            }
        }
        let before = c.clone();
        draw(&mut c, &fish(Species::Idol, 1.0), 0.0, 0.0, 30.0, 30.0, &light(), &|_| 0.5);
        let over = (0..60).flat_map(|y| (0..60).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y) != before.get(x, y)).count();
        assert!(over > 100, "{over}");
    }

    #[test]
    fn fast_species_beat_their_tail_faster() {
        let (mut slow, mut fast) = (0, 0);
        let (tetra, clown) = (fish(Species::Tetra, 1.0), fish(Species::Clown, 1.0));
        let mut prev = (frame_no(&tetra, 0.0), frame_no(&clown, 0.0));
        for i in 1..=600 {
            let t = f64::from(i) / 60.0;
            let now = (frame_no(&tetra, t), frame_no(&clown, t));
            fast += usize::from(now.0 != prev.0);
            slow += usize::from(now.1 != prev.1);
            prev = now;
        }
        assert!(fast > slow && slow >= 55, "{fast} vs {slow}");
    }

    #[test]
    fn the_sheet_has_a_row_per_species_and_puffed_size_and_a_column_per_frame_and_facing() {
        let fb = sheet();
        assert_eq!((fb.w, fb.h), (12 * 40 * 8, 11 * 40 * 8));
        assert_eq!(fb.get(0, 0), SHEET_WATER);
        assert!(fb.px.iter().any(|&p| p != SHEET_WATER));
    }

    #[test]
    fn puffing_leaves_every_species_and_the_normal_puffer_as_they_were() {
        let mut fb = sheet();
        fb.h = Species::ALL.len() as i32 * SHEET_CELL * SHEET_SCALE;
        fb.px.truncate((fb.w * fb.h) as usize);
        assert_eq!(fb.hash(), 0x7060_dc18_cefa_ba25, "{:#x}", fb.hash());
    }

    #[test]
    fn each_puffed_size_is_larger_than_the_one_before_and_in_one_piece() {
        for i in 0..4 {
            let mut before = (0, 0, 0);
            for s in [&frames(Species::Puffer)[i], &puffed_atlas()[0][i], &puffed_atlas()[1][i]] {
                let mut left: Vec<(usize, usize)> = (0..s.h).flat_map(|y| (0..s.w).map(move |x| (x, y))).filter(|&(x, y)| s.at(x, y).is_some()).collect();
                let span = |v: Vec<usize>| v.iter().max().unwrap() - v.iter().min().unwrap() + 1;
                let size = (span(left.iter().map(|c| c.0).collect()), span(left.iter().map(|c| c.1).collect()), left.len());
                assert!(size.0 > before.0 && size.1 > before.1 && size.2 > before.2, "frame {i}: {size:?} after {before:?}");
                before = size;
                // Spines touch the body at a corner at least.
                let mut joined = vec![left.swap_remove(0)];
                while let Some((x, y)) = joined.pop() {
                    let (near, far) = left.into_iter().partition(|c| c.0.abs_diff(x) <= 1 && c.1.abs_diff(y) <= 1);
                    left = far;
                    joined.extend::<Vec<_>>(near);
                }
                assert!(left.is_empty(), "frame {i}, {size:?}: {left:?} loose");
            }
        }
    }

    #[test]
    fn heart_fish_beat_slowly_only_while_they_hold() {
        use crate::sim::{HeartRun, Sim, HEART_GATHER_STEPS, DT};
        let (m, c) = crate::fixtures::by_name("docked").unwrap();
        let mut st = Sim::new(crate::world::World::build(&m, &c), 1, 900).state;
        let hold_start = 900 - 30;
        st.heart = Some(HeartRun { start_step: hold_start - HEART_GATHER_STEPS, centre: st.fish[0].pos, width: 90.0, spots: vec![(0, st.fish[0].pos)] });
        let t0 = hold_start as f64 * DT;
        assert!((beat_time(&st, 0, 0) - (t0 + 30.0 * DT * HOLD_BEAT)).abs() < 1e-9);
        assert_eq!(beat_time(&st, 1, 0), st.time());
        st.heart.as_mut().unwrap().start_step = 900 - 10; // still gathering
        assert_eq!(beat_time(&st, 0, 0), st.time());
        st.heart = None;
        assert_eq!(beat_time(&st, 0, 0), st.time());
    }

    #[test]
    fn the_cleaners_host_beats_slowly_from_its_arrival_to_its_release() {
        use crate::sim::residents::cleaner::{CleanRun, HOLD_STEPS};
        use crate::sim::{Sim, DT};
        let (m, c) = crate::fixtures::by_name("docked").unwrap();
        let mut st = Sim::new(crate::world::World::build(&m, &c), 1, 900).state;
        let mut at = |arrived: Option<u64>, i| {
            st.cleaning = Some(CleanRun { visit: 0, host: 0, start_step: 800, stop: st.fish[0].pos, arrived });
            (beat_time(&st, i, 0), st.time())
        };
        let (beat, time) = at(Some(900), 0);
        assert!((beat - time).abs() < 1e-9, "a jump at the arrival: {beat} against {time}");
        let (beat, _) = at(Some(870), 0);
        assert!((beat - (870.0 + 30.0 * HOLD_BEAT) * DT).abs() < 1e-9, "{beat}");
        for (arrived, i) in [(Some(870), 1), (Some(900 - HOLD_STEPS), 0), (None, 0)] {
            let (beat, time) = at(arrived, i);
            assert_eq!(beat, time, "fish {i}, arrived {arrived:?}");
        }
    }

    /// When the hold ends the fish's clock is the state's again: the slow clock's lag is whole 4-frame cycles, so the
    /// frame does not jump (both beat rates: tetras and silvers are 1.4x, slower species 1x).
    #[test]
    fn the_slow_beat_ends_on_the_frame_it_would_show() {
        use crate::sim::residents::cleaner::HOLD_STEPS;
        use crate::sim::{Fish, Species, HEART_HOLD_STEPS, DT};
        let heart = [Species::Tetra, Species::Silver, Species::Clown].map(|sp| (sp, HEART_HOLD_STEPS));
        let hosts = [Species::Parrot, Species::Tang, Species::Idol, Species::Butterfly].map(|sp| (sp, HOLD_STEPS));
        for (sp, steps) in heart.into_iter().chain(hosts) {
            let hold = steps as f64 * DT;
            for k in 0..10 {
                let mut f = Fish::new(sp, V2::new(0.0, 0.0), V2::new(1.0, 0.0));
                f.phase = k as f64 * 0.97 + 0.13;
                for t0 in [3.517, 271.0333, 1234.5678, 1799.01] {
                    assert_eq!(frame_no(&f, t0 + hold * HOLD_BEAT), frame_no(&f, t0 + hold), "{sp:?} phase {} t0 {t0}", f.phase);
                }
            }
        }
    }
}
