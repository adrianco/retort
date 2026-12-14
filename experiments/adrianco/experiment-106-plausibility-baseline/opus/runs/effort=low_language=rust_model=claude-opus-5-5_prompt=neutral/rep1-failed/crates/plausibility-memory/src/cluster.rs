//! Log template mining (Drain-style fixed-depth tree) and similarity
//! clustering of templates for near-duplicate deduplication (DESIGN.md
//! "Near-duplicates"; ADR 10 `Clusterer`).

use std::collections::HashMap;

fn is_variable(tok: &str) -> bool {
    tok.chars().any(|c| c.is_ascii_digit()) || tok.len() > 24
}

/// Online template miner: messages are grouped by token count and first
/// token (the fixed-depth prefix tree), then matched against templates by
/// token similarity; differing positions become `<*>`.
#[derive(Debug, Default)]
pub struct TemplateMiner {
    groups: HashMap<(usize, String), Vec<usize>>,
    pub templates: Vec<Vec<String>>,
    pub counts: Vec<u64>,
    /// Similarity threshold in percent of positions that must match.
    pub sim_pct: usize,
}

impl TemplateMiner {
    pub fn new() -> Self {
        TemplateMiner { sim_pct: 50, ..Default::default() }
    }

    /// Add a message; returns its template id and whether the template is new.
    pub fn add(&mut self, msg: &str) -> (usize, bool) {
        let toks: Vec<String> =
            msg.split_whitespace().map(|t| if is_variable(t) { "<*>".to_string() } else { t.to_string() }).collect();
        let key = (toks.len(), toks.first().cloned().unwrap_or_default());
        let cands = self.groups.entry(key).or_default();
        let mut best: Option<(usize, usize)> = None;
        for &id in cands.iter() {
            let t = &self.templates[id];
            let same = t.iter().zip(&toks).filter(|(a, b)| a == b || *a == "<*>").count();
            if same * 100 >= self.sim_pct * toks.len().max(1) && best.map_or(true, |(_, s)| same > s) {
                best = Some((id, same));
            }
        }
        if let Some((id, _)) = best {
            let t = &mut self.templates[id];
            for (a, b) in t.iter_mut().zip(&toks) {
                if a != b {
                    *a = "<*>".into();
                }
            }
            self.counts[id] += 1;
            (id, false)
        } else {
            let id = self.templates.len();
            self.templates.push(toks);
            self.counts.push(1);
            cands.push(id);
            (id, true)
        }
    }

    pub fn template(&self, id: usize) -> String {
        self.templates[id].join(" ")
    }
}

/// Clusters templates by similarity so the hot path can treat a cluster as one template.
pub trait Clusterer {
    /// Assign a template to a cluster; returns the cluster id.
    fn assign(&mut self, template: &str) -> u32;
}

/// Feature-hashed bag-of-tokens embedding with flat cosine search. A stand-in
/// for `ruvector-core` HNSW behind the same trait.
pub struct FlatClusterer {
    pub dims: usize,
    pub threshold: f64,
    centroids: Vec<(u32, Vec<f64>)>,
}

impl FlatClusterer {
    pub fn new(dims: usize, threshold: f64) -> Self {
        FlatClusterer { dims, threshold, centroids: vec![] }
    }

    pub fn embed(&self, text: &str) -> Vec<f64> {
        let mut v = vec![0.0; self.dims];
        for tok in text.split_whitespace().filter(|t| *t != "<*>") {
            let mut h: u64 = 0xcbf29ce484222325;
            for b in tok.to_ascii_lowercase().bytes() {
                h = (h ^ b as u64).wrapping_mul(0x100000001b3);
            }
            v[(h % self.dims as u64) as usize] += 1.0;
        }
        let n = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        if n > 0.0 {
            v.iter_mut().for_each(|x| *x /= n);
        }
        v
    }

    pub fn clusters(&self) -> usize {
        self.centroids.len()
    }
}

impl Clusterer for FlatClusterer {
    fn assign(&mut self, template: &str) -> u32 {
        let e = self.embed(template);
        let best = self
            .centroids
            .iter()
            .map(|(id, c)| (*id, c.iter().zip(&e).map(|(a, b)| a * b).sum::<f64>()))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((id, s)) if s >= self.threshold => id,
            _ => {
                let id = self.centroids.len() as u32;
                self.centroids.push((id, e));
                id
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mines_templates_with_variables() {
        let mut m = TemplateMiner::new();
        let (a, new_a) = m.add("connection to 10.0.0.1 timed out after 30s");
        let (b, new_b) = m.add("connection to 10.0.0.7 timed out after 31s");
        let (c, _) = m.add("payment declined for user alice");
        let (d, _) = m.add("payment declined for user bob");
        assert!(new_a && !new_b);
        assert_eq!(a, b);
        assert_eq!(c, d);
        assert_ne!(a, c);
        assert_eq!(m.template(c), "payment declined for user <*>");
        assert_eq!(m.counts[a], 2);
    }

    #[test]
    fn similar_templates_share_a_cluster() {
        let mut cl = FlatClusterer::new(64, 0.7);
        let x = cl.assign("upstream fraud gateway zone a unavailable <*>");
        let y = cl.assign("upstream fraud gateway zone b unavailable <*>");
        let z = cl.assign("disk quota exceeded on volume <*>");
        assert_eq!(x, y);
        assert_ne!(x, z);
        assert_eq!(cl.clusters(), 2);
    }
}
