//! Online log template mining with a fixed-depth parse tree, after Drain
//! (He et al., ICWS 2017). Templates group by token count and first token,
//! then by similarity; differing tokens become `<*>`.
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub struct Template { pub id: u32, pub tokens: Vec<String>, pub count: u64 }

pub struct Drain { sim_threshold: f64, groups: BTreeMap<(usize, String), Vec<u32>>, pub templates: Vec<Template> }

fn is_var(t: &str) -> bool { t.chars().any(|c| c.is_ascii_digit()) }

impl Drain {
    pub fn new(sim_threshold: f64) -> Drain { Drain { sim_threshold, groups: BTreeMap::new(), templates: Vec::new() } }

    /// Add a log line; returns (template id, is_new).
    pub fn add(&mut self, line: &str) -> (u32, bool) {
        let toks: Vec<String> = line.split_whitespace().map(|t| if is_var(t) { "<*>".to_string() } else { t.to_string() }).collect();
        let key = (toks.len(), toks.first().cloned().unwrap_or_default());
        let cands = self.groups.entry(key).or_default();
        let mut best: Option<(u32, f64)> = None;
        for &id in cands.iter() {
            let t = &self.templates[id as usize];
            let same = t.tokens.iter().zip(&toks).filter(|(a, b)| a == b || *a == "<*>").count();
            let sim = if toks.is_empty() { 1.0 } else { same as f64 / toks.len() as f64 };
            if sim >= self.sim_threshold && best.map(|b| sim > b.1).unwrap_or(true) { best = Some((id, sim)); }
        }
        if let Some((id, _)) = best {
            let t = &mut self.templates[id as usize];
            for (a, b) in t.tokens.iter_mut().zip(&toks) { if a != b { *a = "<*>".to_string(); } }
            t.count += 1;
            (id, false)
        } else {
            let id = self.templates.len() as u32;
            self.templates.push(Template { id, tokens: toks, count: 1 });
            cands.push(id);
            (id, true)
        }
    }
}
