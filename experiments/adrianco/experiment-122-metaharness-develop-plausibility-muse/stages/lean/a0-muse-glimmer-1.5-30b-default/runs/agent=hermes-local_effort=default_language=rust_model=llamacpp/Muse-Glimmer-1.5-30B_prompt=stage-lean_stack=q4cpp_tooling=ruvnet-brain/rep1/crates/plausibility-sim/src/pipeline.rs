//! One scenario end to end: generate the stream and the truth, run the reference core over
//! the stream, and score the verdicts (ADR 12, ADR 4).

use std::sync::Arc;

use plausibility_core::Table;
use plausibility_stream::{format_item, parse_record, run_lines};

use crate::generate::{generate, GroundTruth};
use crate::model::TOTAL_SIGNALS;
use crate::scenario::Scenario;
use crate::score::{score, Report};

pub struct Run {
    pub input: String,
    pub truth: String,
    pub output: String,
    pub truth_lines: Vec<GroundTruth>,
    pub report: Report,
}

fn join(lines: &[String]) -> String {
    let mut s = String::with_capacity(lines.iter().map(|l| l.len() + 1).sum());
    for l in lines {
        s.push_str(l);
        s.push('\n');
    }
    s
}

/// Runs the scenario through the reference core and scores it.
pub fn run_scenario(scn: &Scenario) -> Result<Run, String> {
    let gen = generate(scn);
    let input_lines: Vec<String> = gen.items.iter().map(format_item).collect();
    let input = join(&input_lines);
    let truth_text = join(
        &gen.truth
            .iter()
            .map(|t| serde_json::to_string(t).expect("json"))
            .collect::<Vec<_>>(),
    );
    // The filter's series cap comfortably covers the model and any cluster keys.
    let out_lines = run_lines(
        TOTAL_SIGNALS * 4,
        Arc::new(Table::default_table(0)),
        input.lines(),
    )?;
    let recs = out_lines
        .iter()
        .map(|l| parse_record(l))
        .collect::<Result<Vec<_>, _>>()?;
    let report = score(&scn.name, &gen.truth, &recs);
    Ok(Run {
        input,
        truth: truth_text,
        output: join(&out_lines),
        truth_lines: gen.truth,
        report,
    })
}
