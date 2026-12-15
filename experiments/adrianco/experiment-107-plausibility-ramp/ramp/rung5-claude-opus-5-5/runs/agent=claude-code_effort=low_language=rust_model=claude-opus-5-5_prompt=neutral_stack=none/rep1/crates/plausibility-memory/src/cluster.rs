//! Near-duplicate clustering of templates (`ruvector-core` HNSW role). Uses a
//! deterministic hashed bag-of-tokens embedding and flat cosine search.
pub trait Clusterer {
    /// Assign a vector to a cluster, returning its id.
    fn assign(&mut self, v: &[f32]) -> u32;
}

pub const DIM: usize = 64;

/// Hashed token embedding (FNV-1a), L2-normalised.
pub fn embed_tokens(text: &str) -> Vec<f32> {
    let mut v = vec![0f32; DIM];
    for t in text.split_whitespace() {
        let mut h: u64 = 0xcbf29ce484222325;
        for b in t.bytes() { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
        v[(h % DIM as u64) as usize] += 1.0;
    }
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if n > 0.0 { v.iter_mut().for_each(|x| *x /= n); }
    v
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 { a.iter().zip(b).map(|(x, y)| x * y).sum() }

pub struct FlatClusterer { pub threshold: f32, pub centroids: Vec<Vec<f32>> }
impl FlatClusterer { pub fn new(threshold: f32) -> Self { FlatClusterer { threshold, centroids: vec![] } } }

impl Clusterer for FlatClusterer {
    fn assign(&mut self, v: &[f32]) -> u32 {
        let best = self.centroids.iter().enumerate().map(|(i, c)| (i, cosine(c, v))).fold(None, |acc: Option<(usize, f32)>, x| match acc { Some(a) if a.1 >= x.1 => Some(a), _ => Some(x) });
        match best { Some((i, s)) if s >= self.threshold => i as u32, _ => { self.centroids.push(v.to_vec()); (self.centroids.len() - 1) as u32 } }
    }
}
