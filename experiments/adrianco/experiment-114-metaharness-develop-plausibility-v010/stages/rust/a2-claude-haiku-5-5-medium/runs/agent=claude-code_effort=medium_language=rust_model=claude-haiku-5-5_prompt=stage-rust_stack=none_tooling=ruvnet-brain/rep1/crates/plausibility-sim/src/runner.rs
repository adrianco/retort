//! Runs the reference hot path over an input stream (the same records the Collector processor
//! would feed it). This is the only place the simulator calls the filter.

use crate::codec::{encode_record, OutRecord};
use crate::generate::Input;
use plausibility_core::{EngineConfig, Filter, Record, Stats};

pub struct RunResult {
    pub records: Vec<Record>,
    pub stats: Stats,
    /// Tables the filter rejected (fail open: the previous table stayed in force).
    pub rejected_tables: Vec<String>,
}

pub fn run(inputs: &[Input]) -> Result<RunResult, String> {
    let (engine, rest) = match inputs.first() {
        Some(Input::Config(e)) => (*e, &inputs[1..]),
        _ => (EngineConfig::default(), inputs),
    };
    let mut filter = Filter::new(engine).map_err(|e| e.to_string())?;
    let mut records = Vec::new();
    let mut rejected_tables = Vec::new();
    for (n, input) in rest.iter().enumerate() {
        match input {
            Input::Config(_) => {
                return Err(format!(
                    "config record at position {} after the first",
                    n + 1
                ))
            }
            Input::Table(t) => {
                if let Err(e) = filter.install_table(t.clone()) {
                    rejected_tables.push(format!("record {}: {e}", n + 1));
                }
            }
            Input::Sample(s, _) => filter.observe(s, &mut records),
            Input::Tick(t) => filter.tick(*t, &mut records),
            Input::Retire(id) => filter.retire(*id, &mut records),
            Input::Flush => filter.flush(&mut records),
        }
    }
    Ok(RunResult {
        records,
        stats: filter.stats(),
        rejected_tables,
    })
}

pub fn to_jsonl(records: &[Record]) -> String {
    let mut s = String::new();
    for r in records {
        s.push_str(&encode_record(r));
        s.push('\n');
    }
    s
}

/// Compares two output streams field by field (ADR 4): numbers by value, `NaN` equal to `NaN`.
pub fn same_records(a: &[OutRecord], b: &[OutRecord]) -> Result<(), String> {
    if a.len() != b.len() {
        return Err(format!("record counts differ: {} vs {}", a.len(), b.len()));
    }
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        let same = x.kind == y.kind
            && x.series == y.series
            && x.seq_first == y.seq_first
            && x.seq_last == y.seq_last
            && x.t_first_ns == y.t_first_ns
            && x.t_last_ns == y.t_last_ns
            && x.value.to_bits() == y.value.to_bits()
            && x.verdict == y.verdict
            && x.sketch == y.sketch;
        if !same {
            return Err(format!("record {} differs:\n  {:?}\n  {:?}", i + 1, x, y));
        }
    }
    Ok(())
}
