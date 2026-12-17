//! Automatic placement: where each monitor sits in the tank, derived from the X arrangement
//! (pixel positions) plus physical sizes, so an unmeasured setup still lines up.
use crate::config::{Config, ScreenCfg};
use crate::geom::{RectMm, RectPx};
use crate::monitors::MonitorInfo;

/// Bezel assumed on every side of a screen nobody measured.
pub const AUTO_BEZEL_MM: f64 = 8.0;

#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Profile(String),
    Auto,
    SharedScale,
}

/// The part after `layout: ` in the saver's one-line log and in `fishlock monitors`.
impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Profile(n) => write!(f, "profile \"{n}\""),
            Source::Auto => write!(f, "automatic"),
            Source::SharedScale => write!(f, "shared scale (automatic placement overlapped)"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedScreen {
    pub visible: RectMm,
    /// left, right, top, bottom
    pub bezel: [f64; 4],
    pub mirror: bool,
}

impl PlacedScreen {
    pub fn outer(&self) -> RectMm {
        let [l, r, t, b] = self.bezel;
        self.visible.grow(l, r, t, b)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    pub screens: Vec<PlacedScreen>,
    pub source: Source,
    /// (profile name, reason)
    pub rejected: Vec<(String, String)>,
}

/// Below this a reported physical side is an EDID aspect ratio (16x9 mm), not a size.
const MIN_PLAUSIBLE_MM: f64 = 50.0;

/// The monitor's reported mm size made believable; 0.0 on an axis means unknown. RandR may
/// report a rotated monitor's unrotated size (swapped when its orientation strictly disagrees
/// with the pixels'), and EDID may hold only an aspect ratio (then both sides are unknown).
fn sane_size(m: &MonitorInfo) -> [f64; 2] {
    let [mut w, mut h] = [m.w_mm, m.h_mm];
    if w > 0.0 && h > 0.0 && m.w_px > 0 && m.h_px > 0 && (m.w_px > m.h_px) != (w > h) && m.w_px != m.h_px && w != h {
        std::mem::swap(&mut w, &mut h);
    }
    if w < MIN_PLAUSIBLE_MM || h < MIN_PLAUSIBLE_MM {
        return [0.0, 0.0];
    }
    // Some TVs put their aspect ratio times ten (16:9, 16:10) in the EDID: not a size either.
    if matches!((w, h), (160.0, 90.0) | (160.0, 100.0) | (90.0, 160.0) | (100.0, 160.0)) {
        return [0.0, 0.0];
    }
    [w, h]
}

fn mm_per_px(m: &MonitorInfo) -> f64 {
    let [w_mm, h_mm] = sane_size(m);
    let ax = |mm: f64, px: i32| if mm > 0.0 && px > 0 { Some(mm / px as f64) } else { None };
    match (ax(w_mm, m.w_px), ax(h_mm, m.h_px)) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => 0.25,
    }
}

fn size_or(mm: f64, px: i32, scale: f64) -> f64 {
    if mm > 0.0 { mm } else { px as f64 * scale }
}

fn px_rect(m: &MonitorInfo) -> RectPx {
    RectPx::new(m.x, m.y, m.w_px, m.h_px)
}

fn centre(r: &RectPx) -> (f64, f64) {
    (r.x as f64 + r.w as f64 / 2.0, r.y as f64 + r.h as f64 / 2.0)
}

fn sizes_mm(ms: &[MonitorInfo]) -> Vec<[f64; 2]> {
    let scale = ms.iter().map(mm_per_px).fold(0.0, f64::max);
    ms.iter()
        .map(|m| {
            let [w, h] = sane_size(m);
            [size_or(w, m.w_px, scale), size_or(h, m.h_px, scale)]
        })
        .collect()
}

/// For each monitor, the earlier non-mirror monitor it duplicates, if any.
fn mirror_of(ms: &[MonitorInfo]) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; ms.len()];
    for i in 0..ms.len() {
        let a = px_rect(&ms[i]);
        out[i] = (0..i).find(|&j| out[j].is_none() && a.intersect(&px_rect(&ms[j])).is_some());
    }
    out
}

/// Length of the shared range of [a0,a1) and [b0,b1) in px (0 if disjoint).
fn common(a0: i32, a1: i32, b0: i32, b1: i32) -> i64 {
    (a1.min(b1) as i64 - a0.max(b0) as i64).max(0)
}

/// Gap between two ranges in px, 0 if they overlap.
fn gap(a0: i32, a1: i32, b0: i32, b1: i32) -> i64 {
    (a0.max(b0) as i64 - a1.min(b1) as i64).max(0)
}

#[derive(Clone, Copy, PartialEq)]
enum Rel {
    /// Child is left (-1) or right (+1) of the parent.
    Side(i32),
    /// Child is above (-1) or below (+1) the parent.
    Stack(i32),
}

/// How `c` touches `p` in X, if it shares an edge of at least 1 px.
fn touching(p: &RectPx, c: &RectPx) -> Option<Rel> {
    if p.is_empty() || c.is_empty() {
        return None;
    }
    if common(p.y, p.bottom(), c.y, c.bottom()) > 0 {
        if c.x == p.right() {
            return Some(Rel::Side(1));
        }
        if c.right() == p.x {
            return Some(Rel::Side(-1));
        }
    }
    if common(p.x, p.right(), c.x, c.right()) > 0 {
        if c.y == p.bottom() {
            return Some(Rel::Stack(1));
        }
        if c.bottom() == p.y {
            return Some(Rel::Stack(-1));
        }
    }
    None
}

/// Relation for two monitors that do not touch: attach along the axis with the larger gap.
fn detached(p: &RectPx, c: &RectPx) -> Rel {
    let gx = gap(p.x, p.right(), c.x, c.right());
    let gy = gap(p.y, p.bottom(), c.y, c.bottom());
    let (pc, cc) = (centre(p), centre(c));
    if gx >= gy {
        Rel::Side(if cc.0 >= pc.0 { 1 } else { -1 })
    } else {
        Rel::Stack(if cc.1 >= pc.1 { 1 } else { -1 })
    }
}

/// Visible rect for a child of size `[w, h]` attached to the parent's `visible` rect.
fn attach(parent: &RectMm, p_px: &RectPx, c_px: &RectPx, size: [f64; 2], rel: Rel) -> RectMm {
    let [w, h] = size;
    let b = AUTO_BEZEL_MM;
    match rel {
        Rel::Side(dir) => {
            let x = if dir > 0 { parent.right() + 2.0 * b } else { parent.x - 2.0 * b - w };
            RectMm { x, y: parent.bottom() - h, w, h }
        }
        Rel::Stack(dir) => {
            let frac = if p_px.w > 0 { (centre(c_px).0 - p_px.x as f64) / p_px.w as f64 } else { 0.5 };
            let x = parent.x + frac * parent.w - w / 2.0;
            let y = if dir > 0 { parent.bottom() + 2.0 * b } else { parent.y - 2.0 * b - h };
            RectMm { x, y, w, h }
        }
    }
}

/// Place monitors by BFS over touching edges from the largest screen; stragglers join by nearest distance.
fn place_auto(ms: &[MonitorInfo], sizes: &[[f64; 2]], mirror: &[Option<usize>]) -> Vec<Option<RectMm>> {
    let n = ms.len();
    let mut vis: Vec<Option<RectMm>> = vec![None; n];
    let real: Vec<usize> = (0..n).filter(|&i| mirror[i].is_none()).collect();
    let start = match real.iter().copied().reduce(|a, b| {
        let (aa, ab) = (sizes[a][0] * sizes[a][1], sizes[b][0] * sizes[b][1]);
        if ab > aa { b } else { a }
    }) {
        Some(s) => s,
        None => return vis,
    };
    vis[start] = Some(RectMm { x: 0.0, y: 0.0, w: sizes[start][0], h: sizes[start][1] });
    let mut queue = std::collections::VecDeque::from([start]);
    loop {
        while let Some(p) = queue.pop_front() {
            let (pp, pv) = (px_rect(&ms[p]), vis[p].unwrap());
            for &c in &real {
                if vis[c].is_some() {
                    continue;
                }
                let cp = px_rect(&ms[c]);
                if let Some(rel) = touching(&pp, &cp) {
                    vis[c] = Some(attach(&pv, &pp, &cp, sizes[c], rel));
                    queue.push_back(c);
                }
            }
        }
        let mut best: Option<(f64, usize, usize)> = None;
        for &c in real.iter().filter(|&&c| vis[c].is_none()) {
            for &p in real.iter().filter(|&&p| vis[p].is_some()) {
                let (a, b) = (centre(&px_rect(&ms[c])), centre(&px_rect(&ms[p])));
                let d = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
                if best.is_none_or(|(bd, _, _)| d < bd) {
                    best = Some((d, c, p));
                }
            }
        }
        let Some((_, c, p)) = best else { break };
        let (pp, cp) = (px_rect(&ms[p]), px_rect(&ms[c]));
        let rel = touching(&pp, &cp).unwrap_or_else(|| detached(&pp, &cp));
        vis[c] = Some(attach(&vis[p].unwrap(), &pp, &cp, sizes[c], rel));
        queue.push_back(c);
    }
    vis
}

fn overlaps(screens: &[PlacedScreen]) -> bool {
    let real: Vec<RectMm> = screens.iter().filter(|s| !s.mirror).map(|s| s.outer()).collect();
    real.iter().enumerate().any(|(i, a)| {
        real[i + 1..].iter().any(|b| {
            a.right().min(b.right()) - a.x.max(b.x) > 1.0 && a.bottom().min(b.bottom()) - a.y.max(b.y) > 1.0
        })
    })
}

/// Fill in mirrors (copies of their original) and wrap everything as placed screens.
fn finish(vis: Vec<Option<RectMm>>, bezel: [f64; 4], mirror: &[Option<usize>]) -> Vec<PlacedScreen> {
    let zero = RectMm { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
    (0..vis.len())
        .map(|i| {
            let src = mirror[i].unwrap_or(i);
            PlacedScreen { visible: vis[src].unwrap_or(zero), bezel, mirror: mirror[i].is_some() }
        })
        .collect()
}

/// Index into `screens` per monitor (monitors sorted left-to-right).
fn assign_idx(ms: &[MonitorInfo], screens: &[ScreenCfg]) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; ms.len()];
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
        let entries: Vec<usize> = (0..screens.len()).filter(|&e| screens[e].matcher.edid == key).collect();
        let mut free = idx.clone();
        for &e in entries.iter().filter(|&&e| screens[e].matcher.x_order.is_some()) {
            if let Some(&i) = idx.get(screens[e].matcher.x_order.unwrap()) {
                if out[i].is_none() {
                    out[i] = Some(e);
                    free.retain(|&f| f != i);
                }
            }
        }
        let mut rest = free.into_iter();
        for &e in entries.iter().filter(|&&e| screens[e].matcher.x_order.is_none()) {
            if let Some(i) = rest.next() {
                out[i] = Some(e);
            }
        }
    }
    out
}

/// Left-to-right rank of monitor `i` among monitors with the same EDID.
fn edid_rank(ms: &[MonitorInfo], i: usize) -> usize {
    ms[..i].iter().filter(|m| m.edid == ms[i].edid).count()
}

fn monitor_label(ms: &[MonitorInfo], i: usize) -> String {
    format!("{} #{}", ms[i].edid.as_deref().unwrap_or("no-EDID"), edid_rank(ms, i))
}

/// Why the profile's screens do not match the monitors one to one, if they do not.
fn set_mismatch(ms: &[MonitorInfo], screens: &[ScreenCfg], assigned: &[Option<usize>]) -> Option<String> {
    for (e, c) in screens.iter().enumerate() {
        if !assigned.contains(&Some(e)) {
            return Some(match c.matcher.x_order {
                Some(k) => format!("no monitor for {} #{k}", c.matcher.edid),
                None => format!("no monitor for {}", c.matcher.edid),
            });
        }
    }
    let i = assigned.iter().position(|a| a.is_none())?;
    Some(match ms[i].edid.as_deref() {
        Some(k) => format!("monitor {k} is not in it"),
        None => "a monitor without EDID is not in it".to_string(),
    })
}

const MAX_MM: f64 = 20_000.0;
/// A smaller side is a unit mistake (metres typed for mm), never a screen.
const MIN_PROFILE_SIDE_MM: f64 = 20.0;

fn usable(v: f64) -> bool {
    v.is_finite() && v.abs() <= MAX_MM
}

fn screen_unusable(c: &ScreenCfg, size: [f64; 2]) -> bool {
    let nums_ok = c.origin_mm.iter().chain(c.bezel_mm.iter()).chain(size.iter()).all(|&v| usable(v));
    !nums_ok || size.iter().any(|&v| v < MIN_PROFILE_SIDE_MM) || c.bezel_mm.iter().any(|&v| v < 0.0)
}

/// Relations (LeftOf, RightOf, Above, Below) that hold for `a` against `b`; ranges overlapping by `tol` or less count as apart.
fn relations(a: &RectMm, b: &RectMm, tol: f64) -> [bool; 4] {
    [a.right() <= b.x + tol, b.right() <= a.x + tol, a.bottom() <= b.y + tol, b.bottom() <= a.y + tol]
}

fn px_as_mm(m: &MonitorInfo) -> RectMm {
    RectMm { x: m.x as f64, y: m.y as f64, w: m.w_px as f64, h: m.h_px as f64 }
}

/// First pair of monitors whose X relations share nothing with the profile's, as a reason.
fn arrangement_mismatch(ms: &[MonitorInfo], placed: &[PlacedScreen]) -> Option<String> {
    for i in 0..ms.len() {
        for j in i + 1..ms.len() {
            let x = relations(&px_as_mm(&ms[i]), &px_as_mm(&ms[j]), 0.0);
            let p = relations(&placed[i].visible, &placed[j].visible, 1.0);
            if !(0..4).any(|k| x[k] && p[k]) {
                return Some(format!("arrangement differs: {} and {}", monitor_label(ms, i), monitor_label(ms, j)));
            }
        }
    }
    None
}

/// The profile's screens placed on `ms`, or why it was refused.
fn try_profile(ms: &[MonitorInfo], sizes: &[[f64; 2]], mirror: &[Option<usize>], screens: &[ScreenCfg]) -> Result<Vec<PlacedScreen>, String> {
    let assigned = assign_idx(ms, screens);
    if let Some(why) = set_mismatch(ms, screens, &assigned) {
        return Err(why);
    }
    let mut placed = Vec::with_capacity(ms.len());
    for (i, a) in assigned.iter().enumerate() {
        let e = a.expect("checked by set_mismatch");
        let c = &screens[e];
        let [w, h] = c.size_mm.unwrap_or(sizes[i]);
        if screen_unusable(c, [w, h]) {
            return Err(format!("screen {} has an unusable size, origin or bezel", e + 1));
        }
        let visible = RectMm { x: c.origin_mm[0], y: c.origin_mm[1], w, h };
        placed.push(PlacedScreen { visible, bezel: c.bezel_mm, mirror: mirror[i].is_some() });
    }
    match arrangement_mismatch(ms, &placed) {
        Some(why) => Err(why),
        None => Ok(placed),
    }
}

/// `ms` sorted by (x, y); result has the same order and length.
pub fn place(ms: &[MonitorInfo], cfg: &Config) -> Placement {
    let sizes = sizes_mm(ms);
    let mirror = mirror_of(ms);
    let mut rejected = Vec::new();
    for (name, screens) in cfg.profiles() {
        match try_profile(ms, &sizes, &mirror, screens) {
            Ok(screens) => return Placement { screens, source: Source::Profile(name.to_string()), rejected },
            Err(why) => rejected.push((name.to_string(), why)),
        }
    }
    let mut p = place_fallback(ms, &sizes, &mirror);
    p.rejected = rejected;
    p
}

/// Automatic placement from the X arrangement (Auto, else SharedScale if that overlaps).
fn place_fallback(ms: &[MonitorInfo], sizes: &[[f64; 2]], mirror: &[Option<usize>]) -> Placement {
    let auto = finish(place_auto(ms, sizes, mirror), [AUTO_BEZEL_MM; 4], mirror);
    if !overlaps(&auto) {
        return Placement { screens: auto, source: Source::Auto, rejected: Vec::new() };
    }
    let scale = ms.iter().map(mm_per_px).fold(0.0, f64::max);
    let vis = (0..ms.len())
        .map(|i| {
            Some(RectMm { x: ms[i].x as f64 * scale, y: ms[i].y as f64 * scale, w: sizes[i][0], h: sizes[i][1] })
        })
        .collect();
    Placement { screens: finish(vis, [0.0; 4], mirror), source: Source::SharedScale, rejected: Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;

    fn mon(x: i32, y: i32, w_px: i32, h_px: i32, w_mm: f64, h_mm: f64) -> MonitorInfo {
        MonitorInfo { x, y, w_px, h_px, w_mm, h_mm, edid: None }
    }

    fn run(name: &str) -> Placement {
        let (mut ms, _) = fixtures::by_name(name).unwrap();
        ms.sort_by_key(|m| (m.x, m.y));
        place(&ms, &Config::default())
    }

    fn check(p: &Placement, i: usize, want: [f64; 4]) {
        let v = p.screens[i].visible;
        let got = [v.x, v.y, v.w, v.h];
        for k in 0..4 {
            assert!((got[k] - want[k]).abs() < 1e-6, "screen {i}: got {got:?}, want {want:?}");
        }
    }

    fn assert_no_overlap(p: &Placement) {
        assert!(!overlaps(&p.screens), "overlap in {p:?}");
    }

    #[test]
    fn source_displays_as_the_log_line_tail() {
        assert_eq!(Source::Profile("default".into()).to_string(), "profile \"default\"");
        assert_eq!(Source::Auto.to_string(), "automatic");
        assert_eq!(Source::SharedScale.to_string(), "shared scale (automatic placement overlapped)");
    }

    #[test]
    fn wide_right() {
        let p = run("wide-right");
        check(&p, 0, [0.0, 0.0, 797.0, 333.0]);
        check(&p, 1, [813.0, 118.0, 344.0, 215.0]);
        assert_eq!(p.source, Source::Auto);
    }

    #[test]
    fn wide_left() {
        let p = run("wide-left");
        // sorted: laptop first, wide second
        check(&p, 1, [0.0, 0.0, 797.0, 333.0]);
        check(&p, 0, [-360.0, 118.0, 344.0, 215.0]);
    }

    #[test]
    fn row3() {
        let p = run("row3");
        check(&p, 1, [0.0, 0.0, 597.0, 336.0]);
        check(&p, 2, [613.0, 0.0, 597.0, 336.0]);
        check(&p, 0, [-360.0, 121.0, 344.0, 215.0]);
    }

    #[test]
    fn docked_with_empty_config() {
        let p = run("docked");
        check(&p, 0, [0.0, 0.0, 597.0, 336.0]);
        check(&p, 1, [613.0, 0.0, 597.0, 336.0]);
        check(&p, 2, [739.5, 352.0, 344.0, 215.0]);
    }

    #[test]
    fn laptop_centred_under_the_seam() {
        let ms = vec![
            mon(0, 0, 2560, 1440, 597.0, 336.0),
            mon(2560, 0, 2560, 1440, 597.0, 336.0),
            mon(1280, 1440, 2560, 1600, 344.0, 215.0),
        ];
        let mut sorted = ms.clone();
        sorted.sort_by_key(|m| (m.x, m.y));
        let p = place(&sorted, &Config::default());
        let i = sorted.iter().position(|m| m.w_mm == 344.0).unwrap();
        let v = p.screens[i].visible;
        assert!((v.x + v.w / 2.0 - 597.0).abs() < 1e-6, "{v:?}");
        assert_no_overlap(&p);
        assert_eq!(p.source, Source::Auto);
    }

    #[test]
    fn screen_above_gets_negative_y() {
        let ms = vec![mon(0, 0, 1000, 500, 400.0, 200.0), mon(0, 500, 2000, 1000, 800.0, 400.0)];
        // sorted by (x,y): small on top first
        let p = place(&ms, &Config::default());
        assert!(p.screens[0].visible.y < 0.0);
        assert!((p.screens[0].outer().bottom() - p.screens[1].outer().y).abs() < 1e-6);
        assert_no_overlap(&p);
    }

    #[test]
    fn detached_monitor_sits_beside() {
        let ms = vec![mon(0, 0, 1000, 500, 400.0, 200.0), mon(1200, 0, 1000, 500, 400.0, 200.0)];
        let p = place(&ms, &Config::default());
        assert_eq!(p.source, Source::Auto);
        assert!((p.screens[0].outer().right() - p.screens[1].outer().x).abs() < 1e-6);
        assert_no_overlap(&p);
    }

    #[test]
    fn mirrors_copy_their_original() {
        let ms = vec![mon(0, 0, 1000, 500, 400.0, 200.0), mon(0, 0, 1000, 500, 400.0, 200.0)];
        let p = place(&ms, &Config::default());
        assert!(!p.screens[0].mirror);
        assert!(p.screens[1].mirror);
        assert_eq!(p.screens[0].visible, p.screens[1].visible);
        assert_eq!(p.screens[0].bezel, p.screens[1].bezel);
    }

    #[test]
    fn degenerate_input_stays_finite() {
        let finite = |p: &Placement| {
            for s in &p.screens {
                let v = s.visible;
                assert!([v.x, v.y, v.w, v.h].iter().all(|f| f.is_finite()), "{p:?}");
            }
        };
        assert!(place(&[], &Config::default()).screens.is_empty());
        assert_eq!(place(&[], &Config::default()).source, Source::Auto);
        let no_mm = vec![mon(0, 0, 1920, 1080, 0.0, 0.0), mon(1920, 0, 1280, 1024, 0.0, 0.0)];
        finite(&place(&no_mm, &Config::default()));
        let zero = vec![mon(0, 0, 0, 0, 0.0, 0.0), mon(0, 0, 0, 0, 0.0, 0.0), mon(5, 5, 0, 100, 0.0, 50.0)];
        let p = place(&zero, &Config::default());
        assert_eq!(p.screens.len(), 3);
        finite(&p);
    }

    #[test]
    fn all_fixtures_place_without_overlap() {
        for name in fixtures::ALL {
            let p = run(name);
            assert_no_overlap(&p);
            assert_eq!(p.source, Source::Auto, "{name}");
        }
    }

    #[test]
    fn forced_overlap_falls_back_to_shared_scale() {
        let ms = vec![
            mon(0, 0, 3840, 2160, 597.0, 336.0),
            mon(0, 2160, 1280, 1024, 376.0, 301.0),
            mon(1280, 2160, 1280, 1024, 376.0, 301.0),
        ];
        let p = place(&ms, &Config::default());
        assert_eq!(p.source, Source::SharedScale);
        assert_no_overlap(&p);
        assert!(p.screens.iter().all(|s| s.bezel == [0.0; 4]));
    }

    // ---- profiles ----

    fn emon(edid: &str, x: i32, y: i32, w_px: i32, h_px: i32, w_mm: f64, h_mm: f64) -> MonitorInfo {
        MonitorInfo { edid: Some(edid.to_string()), ..mon(x, y, w_px, h_px, w_mm, h_mm) }
    }

    fn sorted(mut ms: Vec<MonitorInfo>) -> Vec<MonitorInfo> {
        ms.sort_by_key(|m| (m.x, m.y));
        ms
    }

    fn finite(p: &Placement) -> bool {
        p.screens.iter().all(|s| {
            let v = s.visible;
            [v.x, v.y, v.w, v.h].iter().chain(s.bezel.iter()).all(|f| f.is_finite())
        })
    }

    fn reasons(p: &Placement) -> String {
        p.rejected.iter().map(|(n, r)| format!("{n}: {r}")).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn docked_profile_is_accepted() {
        let ms = sorted(fixtures::docked());
        let p = place(&ms, &fixtures::docked_config());
        assert_eq!(p.source, Source::Profile("default".to_string()), "{}", reasons(&p));
        assert!(p.rejected.is_empty());
        check(&p, 0, [0.0, 0.0, 597.0, 336.0]);
        check(&p, 1, [613.0, 0.0, 597.0, 336.0]);
        check(&p, 2, [740.0, 460.0, 344.0, 215.0]);
        assert_eq!(p.screens[0].bezel, [8.0, 8.0, 8.0, 20.0]);
        assert_eq!(p.screens[2].bezel, [6.0, 6.0, 6.0, 15.0]);
        assert!(p.screens.iter().all(|s| !s.mirror));
    }

    #[test]
    fn docked_profile_refused_for_row3_by_arrangement() {
        let ms = sorted(fixtures::row3());
        let p = place(&ms, &fixtures::docked_config());
        assert_eq!(p.source, Source::Auto);
        assert_eq!(p.rejected.len(), 1);
        assert_eq!(p.rejected[0].0, "default");
        assert!(p.rejected[0].1.starts_with("arrangement differs"), "{}", reasons(&p));
        assert!(p.rejected[0].1.contains("#0"), "{}", reasons(&p));
    }

    #[test]
    fn docked_profile_refused_for_other_monitor_sets() {
        for name in ["wide-right", "mobile"] {
            let ms = sorted(fixtures::by_name(name).unwrap().0);
            let p = place(&ms, &fixtures::docked_config());
            assert_eq!(p.source, Source::Auto, "{name}");
            assert_eq!(p.rejected.len(), 1, "{name}");
            let r = &p.rejected[0].1;
            assert!(r.starts_with("no monitor for") || r.contains("is not in it"), "{name}: {r}");
        }
    }

    #[test]
    fn matching_profile_wins_when_listed_second() {
        let mut cfg = fixtures::docked_config();
        let row = Config::parse(&format!(
            "[[screen]]\nmatch = {{ edid = \"{lap}\" }}\norigin_mm = [0, 0]\n\
             [[screen]]\nmatch = {{ edid = \"{ext}\", x_order = 0 }}\norigin_mm = [360, 0]\n\
             [[screen]]\nmatch = {{ edid = \"{ext}\", x_order = 1 }}\norigin_mm = [973, 0]\n",
            lap = fixtures::LAP,
            ext = fixtures::EXT
        ))
        .unwrap();
        cfg.layout.push(crate::config::LayoutCfg { name: "row".to_string(), screen: row.screen });
        let ms = sorted(fixtures::row3());
        let p = place(&ms, &cfg);
        assert_eq!(p.source, Source::Profile("row".to_string()), "{}", reasons(&p));
        assert_eq!(p.rejected.len(), 1);
        assert_eq!(p.rejected[0].0, "default");
        check(&p, 0, [0.0, 0.0, 344.0, 215.0]);
        check(&p, 1, [360.0, 0.0, 597.0, 336.0]);
        check(&p, 2, [973.0, 0.0, 597.0, 336.0]);
    }

    fn two_ext(first: (usize, f64), second: (usize, f64)) -> Config {
        Config::parse(&format!(
            "[[screen]]\nmatch = {{ edid = \"{e}\", x_order = {} }}\norigin_mm = [{}, 0]\n\
             [[screen]]\nmatch = {{ edid = \"{e}\", x_order = {} }}\norigin_mm = [{}, 0]\n",
            first.0,
            first.1,
            second.0,
            second.1,
            e = fixtures::EXT
        ))
        .unwrap()
    }

    fn two_ext_monitors() -> Vec<MonitorInfo> {
        vec![
            emon(fixtures::EXT, 0, 0, 2560, 1440, 597.0, 336.0),
            emon(fixtures::EXT, 2560, 0, 2560, 1440, 597.0, 336.0),
        ]
    }

    #[test]
    fn x_order_is_respected() {
        let ms = two_ext_monitors();
        // Swapped x_order: the left monitor would sit right of the other in mm, but X says the opposite.
        let p = place(&ms, &two_ext((1, 0.0), (0, 613.0)));
        assert_eq!(p.source, Source::Auto, "swapped x_order is an arrangement mismatch");
        assert!(p.rejected[0].1.starts_with("arrangement differs"), "{}", reasons(&p));
        // Entry x_order = 1 listed FIRST still lands on the right monitor.
        let p = place(&ms, &two_ext((1, 613.0), (0, 0.0)));
        assert_eq!(p.source, Source::Profile("default".to_string()), "{}", reasons(&p));
        assert_eq!(p.screens[0].visible.x, 0.0);
        assert_eq!(p.screens[1].visible.x, 613.0);
    }

    #[test]
    fn identical_edids_without_x_order_go_left_to_right() {
        let cfg = Config::parse(&format!(
            "[[screen]]\nmatch = {{ edid = \"{e}\" }}\norigin_mm = [0, 0]\n\
             [[screen]]\nmatch = {{ edid = \"{e}\" }}\norigin_mm = [613, 0]\n",
            e = fixtures::EXT
        ))
        .unwrap();
        let p = place(&two_ext_monitors(), &cfg);
        assert_eq!(p.source, Source::Profile("default".to_string()), "{}", reasons(&p));
        assert_eq!(p.screens[0].visible.x, 0.0);
        assert_eq!(p.screens[1].visible.x, 613.0);
    }

    #[test]
    fn unusable_numbers_are_rejected() {
        let ms = sorted(fixtures::docked());
        let first = "origin_mm = [0, 0]\n";
        let bad = [
            "origin_mm = [nan, 0]\n".to_string(),
            "origin_mm = [0, inf]\n".to_string(),
            format!("{first}size_mm = [inf, 336]\n"),
            format!("{first}size_mm = [0, 336]\n"),
            format!("{first}size_mm = [597, -5]\n"),
            "origin_mm = [1e12, 0]\n".to_string(),
            format!("{first}bezel_mm = [-1, 0, 0, 0]\n"),
            format!("{first}bezel_mm = [nan, 0, 0, 0]\n"),
        ];
        for b in bad {
            let toml = fixtures::DOCKED_TOML.replacen(first, &b, 1);
            // The original first entry has its own bezel_mm line; drop it when the case adds one.
            let toml = if b.contains("bezel_mm") { toml.replacen("bezel_mm = [8, 8, 8, 20]\n", "", 1) } else { toml };
            let cfg = Config::parse(&toml).unwrap_or_else(|e| panic!("{b}: {e}"));
            let p = place(&ms, &cfg);
            assert_eq!(p.source, Source::Auto, "{b}");
            assert!(finite(&p), "{b}");
            assert_eq!(p.rejected.len(), 1, "{b}");
            assert!(p.rejected[0].1.contains("unusable"), "{b}: {}", reasons(&p));
        }
    }

    #[test]
    fn profile_size_must_match_monitor_count() {
        let ms = sorted(fixtures::docked());
        let mut fewer = fixtures::docked_config();
        fewer.screen.pop();
        let p = place(&ms, &fewer);
        assert_eq!(p.source, Source::Auto);
        assert!(p.rejected[0].1.contains("is not in it"), "{}", reasons(&p));
        let mut more = fixtures::docked_config();
        let extra = more.screen[0].clone();
        more.screen.push(extra);
        let p = place(&ms, &more);
        assert_eq!(p.source, Source::Auto);
        assert!(p.rejected[0].1.starts_with("no monitor for"), "{}", reasons(&p));
    }

    const ISRAEL: &str = r#"
# fishlock layout.
[[screen]]
match = { edid = "DUS-2700-00000001", x_order = 0 }
origin_mm = [0.0, 0.0]
size_mm = [597.0, 336.0]
bezel_mm = [7.0, 7.0, 7.0, 18.0]

[[screen]]
match = { edid = "CSO-1615-00000000", x_order = 0 }
origin_mm = [432.0, 422.0]
size_mm = [344.0, 215.0]
bezel_mm = [6.0, 6.0, 8.0, 20.0]

[[screen]]
match = { edid = "DUS-2700-00000001", x_order = 1 }
origin_mm = [611.0, 0.0]
size_mm = [597.0, 336.0]
bezel_mm = [7.0, 7.0, 7.0, 18.0]
"#;

    #[test]
    fn real_file_on_the_ultrawide_setup_falls_back_to_auto() {
        let cfg = Config::parse(ISRAEL).unwrap();
        let ms = sorted(vec![
            emon("SAM-0F1E-43575354", 0, 0, 3440, 1440, 797.0, 333.0),
            emon("CSO-1615-00000000", 3440, 0, 2560, 1600, 344.0, 215.0),
        ]);
        let p = place(&ms, &cfg);
        assert_eq!(p.source, Source::Auto);
        assert_eq!(p.rejected.len(), 1);
        assert!(p.screens[1].visible.x >= 797.0, "{p:?}");
    }

    #[test]
    fn real_file_on_the_docked_setup_is_accepted() {
        let cfg = Config::parse(ISRAEL).unwrap();
        let ms = sorted(vec![
            emon("DUS-2700-00000001", 0, 0, 2560, 1440, 597.0, 336.0),
            emon("DUS-2700-00000001", 2560, 0, 2560, 1440, 597.0, 336.0),
            emon("CSO-1615-00000000", 1280, 1440, 2560, 1600, 344.0, 215.0),
        ]);
        let p = place(&ms, &cfg);
        assert_eq!(p.source, Source::Profile("default".to_string()), "{}", reasons(&p));
        let laptop = ms.iter().position(|m| m.w_mm == 344.0).unwrap();
        check(&p, laptop, [432.0, 422.0, 344.0, 215.0]);
    }

    #[test]
    fn rotated_monitor_with_unrotated_mm_is_swapped() {
        let p = place(&[mon(0, 0, 1440, 2560, 597.0, 336.0)], &Config::default());
        check(&p, 0, [0.0, 0.0, 336.0, 597.0]);
    }

    #[test]
    fn implausible_edid_size_falls_back_to_pixels_times_scale() {
        let tv = mon(0, 0, 3840, 2160, 16.0, 9.0);
        let p = place(std::slice::from_ref(&tv), &Config::default());
        assert!(p.screens[0].visible.w > 300.0, "{p:?}");
        let lap = mon(3840, 0, 2560, 1600, 344.0, 215.0);
        let p = place(&[tv, lap], &Config::default());
        assert!(p.screens[0].visible.w > 300.0, "{p:?}");
        assert!((p.screens[0].visible.w / p.screens[0].visible.h - 16.0 / 9.0).abs() < 0.01);
        assert!((p.screens[1].visible.w - 344.0).abs() < 1e-6);
    }

    /// Some TVs put 160x90 or 160x100 mm (their aspect ratio times ten) in the EDID: both sides pass
    /// the 50 mm limit, but it is not a size. Swapped forms (a rotated TV) too.
    #[test]
    fn tv_reporting_its_aspect_ratio_times_ten_is_unknown() {
        let lap = mon(3840, 0, 2560, 1600, 344.0, 215.0);
        for (px, mm) in [((3840, 2160), (160.0, 90.0)), ((3840, 2160), (90.0, 160.0)), ((2560, 1600), (160.0, 100.0)), ((1600, 2560), (160.0, 100.0)), ((1600, 2560), (100.0, 160.0))] {
            let tv = mon(0, 0, px.0, px.1, mm.0, mm.1);
            let p = place(&[tv, lap.clone()], &Config::default());
            let v = p.screens[0].visible;
            assert!(v.w.max(v.h) > 300.0, "{px:?} {mm:?}: a {:.0} x {:.0} mm screen", v.w, v.h);
        }
        // A real small size stays believed.
        let p = place(&[mon(0, 0, 1280, 800, 160.0, 91.0)], &Config::default());
        assert!((p.screens[0].visible.w - 160.0).abs() < 1e-6, "{p:?}");
    }

    #[test]
    fn explicit_profile_size_overrides_sanity() {
        let cfg = Config::parse(
            "[[screen]]\nmatch = { edid = \"TV-0001-00000000\" }\norigin_mm = [0, 0]\nsize_mm = [60, 40]",
        )
        .unwrap();
        let p = place(&[emon("TV-0001-00000000", 0, 0, 3840, 2160, 16.0, 9.0)], &cfg);
        assert_eq!(p.source, Source::Profile("default".to_string()), "{}", reasons(&p));
        check(&p, 0, [0.0, 0.0, 60.0, 40.0]);
    }

    #[test]
    fn profile_sizes_in_metres_or_tiny_are_rejected() {
        for size in ["[0.597, 0.336]", "[1e-10, 200]"] {
            let cfg = Config::parse(&format!(
                "[[screen]]\nmatch = {{ edid = \"TV-0001-00000000\" }}\norigin_mm = [0, 0]\nsize_mm = {size}"
            ))
            .unwrap();
            let p = place(&[emon("TV-0001-00000000", 0, 0, 2560, 1440, 597.0, 336.0)], &cfg);
            assert_eq!(p.source, Source::Auto, "{size}");
            assert_eq!(p.rejected.len(), 1, "{size}");
        }
    }
}
