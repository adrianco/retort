//! Self-contained HTML view of a recorded run (ADR 11): signal timeline with the verdict
//! stream and injected faults on one axis, plus the scoreboard. No external assets.
use crate::json;
use crate::score::{OutRec, Truth};

pub struct Point {
    pub t: i64,
    pub v: f64,
}

pub fn points_for(input: &str, series: u64) -> Vec<Point> {
    let mut v = vec![];
    for l in input.lines() {
        if let Ok(j) = json::parse(l) {
            if j.get("series").and_then(|x| x.as_u64()) == Some(series) {
                if let (Some(t), Some(val)) = (j.get("t").and_then(|x| x.as_i64()), j.get("v").and_then(|x| x.as_f64())) {
                    if val.is_finite() {
                        v.push(Point { t, v: val });
                    }
                }
            }
        }
    }
    v
}

pub fn render(series: u64, label: &str, pts: &[Point], recs: &[OutRec], truth: &[Truth], scoreboard: &str) -> String {
    let (w, h, pad) = (900.0, 260.0, 40.0);
    let (t0, t1) = (pts.iter().map(|p| p.t).min().unwrap_or(0), pts.iter().map(|p| p.t).max().unwrap_or(1).max(1));
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for p in pts.iter().filter(|p| p.v.abs() < 1e8) {
        lo = lo.min(p.v);
        hi = hi.max(p.v);
    }
    if lo > hi {
        lo = 0.0;
        hi = 1.0;
    }
    if hi == lo {
        hi = lo + 1.0;
    }
    let x = |t: i64| pad + (t - t0) as f64 / (t1 - t0).max(1) as f64 * (w - 2.0 * pad);
    let y = |v: f64| h - pad - (v - lo) / (hi - lo) * (h - 2.0 * pad);
    let mut svg = format!("<svg viewBox='0 0 {w} {h}' width='{w}' height='{h}' style='background:#fff;border:1px solid #ccc'>");
    for t in truth.iter().filter(|t| t.ids.contains(&series)) {
        svg += &format!("<rect x='{:.1}' y='{}' width='{:.1}' height='{}' fill='#f3c' opacity='0.15'><title>injected hazard {}</title></rect>",
            x(t.start), pad / 2.0, (x(t.end) - x(t.start)).max(1.0), h - pad * 1.5, t.hazard);
    }
    let line: Vec<String> = pts.iter().filter(|p| p.v.abs() < 1e8).map(|p| format!("{:.1},{:.1}", x(p.t), y(p.v))).collect();
    svg += &format!("<polyline fill='none' stroke='#036' stroke-width='1' points='{}'/>", line.join(" "));
    for r in recs.iter().filter(|r| r.series == series && r.flags & 0x03FF != 0) {
        let at = if r.kind == "missing" || r.kind == "sample" { r.t } else { r.t_first };
        svg += &format!("<line x1='{0:.1}' x2='{0:.1}' y1='{1}' y2='{2}' stroke='#d00' stroke-width='1.5'><title>{3} flags={4}</title></line>", x(at), pad / 2.0, h - pad / 2.0, r.kind, r.flags);
    }
    svg += "</svg>";
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;");
    format!("<!doctype html><meta charset='utf-8'><title>Plausibility run</title><body style='font-family:sans-serif'><h2>Signal timeline: {}</h2><p>Blue: raw values. Red ticks: records carrying hazard flags. Shaded: injected faults (ground truth).</p>{}<h2>Scoreboard</h2><pre>{}</pre></body>", esc(label), svg, esc(scoreboard))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renders_self_contained_html() {
        let pts = vec![Point { t: 0, v: 1.0 }, Point { t: 10, v: 3.0 }];
        let recs = vec![OutRec { kind: "sample".into(), series: 1, t_first: 5, t: 5, a: 5, flags: 4, suppressed: 0 }];
        let truth = vec![Truth { id: 0, hazard: 3, ids: vec![1], start: 4, end: 8, grace: 1, derived: false }];
        let h = render(1, "a<b", &pts, &recs, &truth, "score");
        assert!(h.contains("<svg") && h.contains("stroke='#d00'") && h.contains("a&lt;b"));
        assert!(!h.contains("http://") || h.contains("www.w3.org") == false);
    }
}
