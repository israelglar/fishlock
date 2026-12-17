//! Automatic placement: where each monitor sits in the tank, derived from the X arrangement
//! (pixel positions) plus physical sizes, so an unmeasured setup still lines up.
use crate::config::Config;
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

pub(crate) fn mm_per_px(m: &MonitorInfo) -> f64 {
    let ax = |mm: f64, px: i32| if mm > 0.0 && px > 0 { Some(mm / px as f64) } else { None };
    match (ax(m.w_mm, m.w_px), ax(m.h_mm, m.h_px)) {
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => 0.25,
    }
}

pub(crate) fn size_or(mm: f64, px: i32, scale: f64) -> f64 {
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
    ms.iter().map(|m| [size_or(m.w_mm, m.w_px, scale), size_or(m.h_mm, m.h_px, scale)]).collect()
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
                if best.map_or(true, |(bd, _, _)| d < bd) {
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

/// `ms` sorted by (x, y); result has the same order and length.
pub fn place(ms: &[MonitorInfo], _cfg: &Config) -> Placement {
    let sizes = sizes_mm(ms);
    let mirror = mirror_of(ms);
    let auto = finish(place_auto(ms, &sizes, &mirror), [AUTO_BEZEL_MM; 4], &mirror);
    if !overlaps(&auto) {
        return Placement { screens: auto, source: Source::Auto, rejected: Vec::new() };
    }
    let scale = ms.iter().map(mm_per_px).fold(0.0, f64::max);
    let vis = (0..ms.len())
        .map(|i| {
            Some(RectMm { x: ms[i].x as f64 * scale, y: ms[i].y as f64 * scale, w: sizes[i][0], h: sizes[i][1] })
        })
        .collect();
    Placement { screens: finish(vis, [0.0; 4], &mirror), source: Source::SharedScale, rejected: Vec::new() }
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
}
