//! State memory and template clustering on `ruvector-core` (ADR 14).

use plausibility_core::{Record, RecordKind, HAZARD_MASK};
use plausibility_sim::SeriesInfo;
use ruvector_core::embeddings::default_space_identity;
use ruvector_core::types::{DbOptions, DistanceMetric};
use ruvector_core::{EmbeddingProvider, EmbeddingRole, EmbeddingSpaceIdentity, SearchQuery, VectorDB, VectorEntry};
use serde_json::json;
use std::collections::HashMap;

fn memory_db(dimensions: usize, metric: DistanceMetric) -> VectorDB {
    VectorDB::new(DbOptions {
        dimensions,
        distance_metric: metric,
        storage_path: String::new(),
        hnsw_config: None,
        quantization: None,
    })
    .expect("in-memory ruvector-core database")
}

/// Deterministic feature embedder for a window of multi-signal state:
/// a bias term, then per series (catalog order) the fraction of samples in
/// the window carrying any hazard flag and the mean confidence deficit.
pub fn embed_window(catalog: &[SeriesInfo], recs: &[Record]) -> Vec<f32> {
    let idx: HashMap<u64, usize> = catalog.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    let mut flagged = vec![0f32; catalog.len()];
    let mut deficit = vec![0f32; catalog.len()];
    let mut total = vec![0f32; catalog.len()];
    for r in recs {
        if let Some(&i) = idx.get(&r.series) {
            let w = if r.kind == RecordKind::Missing { 1.0 } else { r.count as f32 };
            total[i] += w;
            if r.verdict.flags & HAZARD_MASK != 0 {
                flagged[i] += w;
            }
            deficit[i] += w * (255 - r.verdict.confidence) as f32 / 255.0;
        }
    }
    let mut v = vec![1.0f32];
    for i in 0..catalog.len() {
        let t = total[i].max(1.0);
        v.push(flagged[i] / t);
        v.push(deficit[i] / t);
    }
    v
}

/// Labelled windows of system state stored in a ruvector-core `VectorDB`.
pub struct StateMemory {
    db: VectorDB,
    dims: usize,
}

impl StateMemory {
    pub fn new(dims: usize) -> StateMemory {
        StateMemory { db: memory_db(dims, DistanceMetric::Euclidean), dims }
    }

    pub fn remember(&self, window: Vec<f32>, label: &str) {
        assert_eq!(window.len(), self.dims);
        let meta = HashMap::from([("label".to_string(), json!(label))]);
        self.db.insert(VectorEntry { id: None, vector: window, metadata: Some(meta) }).expect("insert");
    }

    /// Nearest labelled state and its distance.
    pub fn recall(&self, window: Vec<f32>) -> Option<(String, f32)> {
        let res = self.db.search(SearchQuery { vector: window, k: 1, filter: None, ef_search: None }).ok()?;
        let r = res.into_iter().next()?;
        let label = r.metadata.as_ref()?.get("label")?.as_str()?.to_string();
        Some((label, r.score))
    }

    pub fn len(&self) -> usize {
        self.db.len().unwrap_or(0)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Telemetry log-template embedder (ADR 16 candidate): masks variable
/// tokens, then hashes word unigrams and bigrams into a normalised vector.
/// Implements ruVector's `EmbeddingProvider`.
pub struct TemplateEmbedder {
    dims: usize,
    identity: EmbeddingSpaceIdentity,
}

impl TemplateEmbedder {
    pub fn new(dims: usize) -> Self {
        TemplateEmbedder { dims, identity: default_space_identity("plausibility", "log-template-v1", dims) }
    }

    pub fn mask(text: &str) -> String {
        text.split_whitespace()
            .map(|w| if w.chars().any(|c| c.is_ascii_digit()) { "<*>" } else { w })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

impl EmbeddingProvider for TemplateEmbedder {
    fn embed_for(&self, _role: EmbeddingRole, text: &str) -> ruvector_core::Result<Vec<f32>> {
        let masked = Self::mask(text);
        let toks: Vec<&str> = masked.split(' ').collect();
        let mut v = vec![0f32; self.dims];
        for (i, t) in toks.iter().enumerate() {
            v[(fnv(t) % self.dims as u64) as usize] += 1.0;
            if i + 1 < toks.len() {
                v[(fnv(&format!("{t} {}", toks[i + 1])) % self.dims as u64) as usize] += 0.5;
            }
        }
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
        if n > 0.0 {
            v.iter_mut().for_each(|x| *x /= n);
        }
        Ok(v)
    }
    fn embedding_space(&self) -> &EmbeddingSpaceIdentity {
        &self.identity
    }
    fn dimensions(&self) -> usize {
        self.dims
    }
    fn name(&self) -> &str {
        "plausibility-log-template"
    }
}

/// Assigns cluster ids to novel templates (ADR 10 `Clusterer`).
pub trait Clusterer {
    /// Returns (cluster id, whether this created a new cluster).
    fn assign(&mut self, template: &str) -> (u32, bool);
}

/// Similarity clustering of templates in a ruvector-core `VectorDB`; the
/// embedding cost is paid once per new pattern.
pub struct VectorClusterer {
    db: VectorDB,
    embedder: TemplateEmbedder,
    /// Cosine distance below which a template joins an existing cluster.
    pub threshold: f32,
    next: u32,
    cache: HashMap<String, u32>,
}

impl VectorClusterer {
    pub fn new(threshold: f32) -> Self {
        let embedder = TemplateEmbedder::new(128);
        VectorClusterer { db: memory_db(128, DistanceMetric::Cosine), embedder, threshold, next: 0, cache: HashMap::new() }
    }
    pub fn clusters(&self) -> u32 {
        self.next
    }
}

impl Clusterer for VectorClusterer {
    fn assign(&mut self, template: &str) -> (u32, bool) {
        let key = TemplateEmbedder::mask(template);
        if let Some(c) = self.cache.get(&key) {
            return (*c, false);
        }
        let v = self.embedder.embed_passage(&key).expect("embed");
        let hit = self
            .db
            .search(SearchQuery { vector: v.clone(), k: 1, filter: None, ef_search: None })
            .ok()
            .and_then(|r| r.into_iter().next())
            .filter(|r| r.score <= self.threshold)
            .and_then(|r| r.metadata?.get("cluster")?.as_u64());
        let (c, new) = match hit {
            Some(c) => (c as u32, false),
            None => {
                self.next += 1;
                (self.next - 1, true)
            }
        };
        let meta = HashMap::from([("cluster".to_string(), json!(c))]);
        self.db.insert(VectorEntry { id: None, vector: v, metadata: Some(meta) }).expect("insert");
        self.cache.insert(key, c);
        (c, new)
    }
}
