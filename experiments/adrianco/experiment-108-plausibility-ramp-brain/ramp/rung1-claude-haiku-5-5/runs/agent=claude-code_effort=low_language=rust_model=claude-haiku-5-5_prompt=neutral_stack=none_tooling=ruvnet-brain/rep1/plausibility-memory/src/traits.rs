//! Small traits the cold path depends on (ADR 10). Each ruVector-backed implementation
//! sits behind one of these so a crate that does not suit telemetry can be replaced.

/// Kinds of relation between series in the topology graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    /// `a` feeds `b` (a dependency): used for "neighbours busy" (hazard 2).
    Feeds,
    /// `a` and `b` are two measures of the same quantity (hazard 4, cross-signal).
    Redundant,
    /// `a` and `b` must agree on schema version (hazard 9).
    Coordinates,
    /// `a` and `b` are on the same canary path (hazard 10).
    Path,
}

impl EdgeKind {
    pub fn name(self) -> &'static str {
        match self {
            EdgeKind::Feeds => "FEEDS",
            EdgeKind::Redundant => "REDUNDANT",
            EdgeKind::Coordinates => "COORDINATES",
            EdgeKind::Path => "PATH",
        }
    }
}

/// The topology graph of series. Edges are treated as undirected by the cold checks.
pub trait Topology {
    fn edges(&self, kind: EdgeKind) -> Vec<(u64, u64)>;
}

/// Checks whether two redundant measures of one quantity disagree (hazard 4).
pub trait Coherence {
    fn disagree(&self, a: f64, b: f64) -> bool;
}

/// Relative-tolerance coherence: disagree when the difference exceeds `tol` times the
/// larger magnitude. Two zeros agree. Non-finite values disagree.
pub struct RelativeCoherence {
    pub tol: f64,
}

impl Coherence for RelativeCoherence {
    fn disagree(&self, a: f64, b: f64) -> bool {
        if !a.is_finite() || !b.is_finite() {
            return true;
        }
        let scale = a.abs().max(b.abs());
        scale > 0.0 && (a - b).abs() > self.tol * scale
    }
}

/// Two-sided drift detector on a scalar stream (hazard 10, ADR 14).
pub trait Drift {
    /// Feed one observation. Returns true when drift is raised; the detector resets itself.
    fn observe(&mut self, x: f64) -> bool;
}
