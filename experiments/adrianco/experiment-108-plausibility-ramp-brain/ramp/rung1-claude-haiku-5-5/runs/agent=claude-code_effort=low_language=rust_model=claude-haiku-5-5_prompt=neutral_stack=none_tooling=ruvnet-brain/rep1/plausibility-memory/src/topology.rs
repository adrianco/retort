//! Topology backed by ruVector's graph database (`ruvector-graph`, pinned at 36563ff).

use crate::traits::{EdgeKind, Topology};
use ruvector_graph::{EdgeBuilder, GraphDB, Node, NodeBuilder};

/// Series are nodes labelled `Series` with id `s<decimal series id>`. Decimal strings
/// keep ids above 2^53 exact (ADR 4).
pub struct GraphTopology {
    db: GraphDB,
}

fn node_id(series: u64) -> String {
    format!("s{series}")
}

fn parse_id(id: &str) -> Option<u64> {
    id.strip_prefix('s')?.parse().ok()
}

impl GraphTopology {
    pub fn new() -> Self {
        GraphTopology { db: GraphDB::new() }
    }

    /// Add a series node if absent.
    pub fn add_series(&self, series: u64) {
        let id = node_id(series);
        if self.db.get_node(&id).is_none() {
            let node: Node = NodeBuilder::new().id(id).label("Series").build();
            let _ = self.db.create_node(node);
        }
    }

    /// Record a relation. Both series are added if absent.
    pub fn relate(&self, kind: EdgeKind, a: u64, b: u64) {
        self.add_series(a);
        self.add_series(b);
        let edge = EdgeBuilder::new(node_id(a), node_id(b), kind.name()).build();
        let _ = self.db.create_edge(edge);
    }
}

impl Default for GraphTopology {
    fn default() -> Self {
        Self::new()
    }
}

impl Topology for GraphTopology {
    fn edges(&self, kind: EdgeKind) -> Vec<(u64, u64)> {
        let mut out: Vec<(u64, u64)> = self
            .db
            .get_edges_by_type(kind.name())
            .iter()
            .filter_map(|e| Some((parse_id(&e.from)?, parse_id(&e.to)?)))
            .collect();
        out.sort_unstable();
        out
    }
}

/// In-memory topology for tests and for callers that do not want a graph database.
#[derive(Default)]
pub struct StaticTopology {
    pub edges: Vec<(EdgeKind, u64, u64)>,
}

impl Topology for StaticTopology {
    fn edges(&self, kind: EdgeKind) -> Vec<(u64, u64)> {
        self.edges.iter().filter(|e| e.0 == kind).map(|e| (e.1, e.2)).collect()
    }
}
