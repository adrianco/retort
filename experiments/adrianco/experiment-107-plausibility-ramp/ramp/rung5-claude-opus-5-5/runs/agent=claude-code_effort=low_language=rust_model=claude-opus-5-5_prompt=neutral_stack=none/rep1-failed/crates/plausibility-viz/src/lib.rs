//! Visualisation (ADR 11). One event interface (`verdict`, `truth`, `score`,
//! `health` events as JSON lines) with two sources: embedded in a
//! self-contained HTML page, or streamed by `serve` over Server-Sent Events.
use plausibility_io::{json::esc, write_output};
use plausibility_sim::{score, series_name, Injection, Run};

pub const PAGE: &str = include_str!("../../../viz/index.html");

/// Build the event stream for a recorded run.
pub fn events(run: &Run) -> Vec<String> {
    let mut ev = vec![];
    for (id, _) in &run.intervals { ev.push(format!("{{\"type\":\"series\",\"series\":\"{id}\",\"name\":{}}}", esc(&series_name(*id)))); }
    for inj in &run.ground_truth { ev.push(format!("{{\"type\":\"truth\",\"truth\":{}}}", inj.to_json())); }
    for o in &run.outputs { ev.push(format!("{{\"type\":\"verdict\",\"v\":{}}}", write_output(o))); }
    let s = score::score(&run.ground_truth, &run.outputs, &run.intervals);
    ev.push(format!("{{\"type\":\"score\",\"score\":{}}}", s.to_json()));
    let samples = run.inputs.iter().filter(|i| matches!(i, plausibility_io::Input::Sample(_))).count();
    ev.push(format!("{{\"type\":\"health\",\"series\":{},\"samples_in\":{},\"records_out\":{}}}", run.intervals.len(), samples, run.outputs.len()));
    ev
}

/// Events from recorded files (outputs.jsonl and optional ground_truth.jsonl).
pub fn events_from_files(outputs: &str, truth: Option<&str>) -> Result<Vec<String>, String> {
    let outs = plausibility_io::parse_outputs(outputs)?;
    let gt: Vec<Injection> = truth.unwrap_or("").lines().filter(|l| !l.trim().is_empty()).map(Injection::from_json).collect::<Result<_, _>>()?;
    let mut ids: Vec<u64> = outs.iter().map(|o| o.series).collect(); ids.sort(); ids.dedup();
    let run = Run { inputs: vec![], outputs: outs, ground_truth: gt, intervals: ids.iter().map(|&i| (i, plausibility_sim::SEC)).collect() };
    Ok(events(&run))
}

/// A self-contained HTML page with the events embedded.
pub fn render(events: &[String]) -> String {
    let data = format!("<script>window.PLAUSIBILITY_EVENTS=[{}];</script>", events.join(",\n").replace("</", "<\\/"));
    PAGE.replace("<!--DATA-->", &data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_embeds_valid_events() {
        let sc = plausibility_sim::Scenario::parse("name = \"t\"\nduration_s = 10\n[[injection]]\nhazard = \"delayed\"\nseries = [1001]\nstart_s = 3\nend_s = 6\n").unwrap();
        let run = plausibility_sim::simulate(&sc);
        let ev = events(&run);
        for e in &ev { plausibility_io::json::parse(e).unwrap(); }
        assert!(ev.iter().any(|e| e.contains("\"type\":\"truth\"")));
        assert!(ev.last().unwrap().contains("\"health\""));
        let html = render(&ev);
        assert!(html.contains("PLAUSIBILITY_EVENTS") && html.contains("<svg") && !html.contains("<!--DATA-->"));
    }
}
