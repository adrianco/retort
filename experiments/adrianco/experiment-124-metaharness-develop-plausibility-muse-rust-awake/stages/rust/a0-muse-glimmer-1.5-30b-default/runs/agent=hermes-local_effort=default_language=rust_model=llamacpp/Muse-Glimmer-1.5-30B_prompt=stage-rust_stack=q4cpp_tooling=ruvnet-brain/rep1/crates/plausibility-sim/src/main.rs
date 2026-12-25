use plausibility_core::{
    record_from_json, record_to_json, Config, Filter, Record, RecordKind, ThresholdTable,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

// ---------- PRNG (ADR 12): SplitMix64 seeding -> xoshiro256** ----------
const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

pub struct SplitMix64 {
    state: u64,
}
impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GOLDEN);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

pub struct Xoshiro256StarStar {
    s: [u64; 4],
}
impl Xoshiro256StarStar {
    pub fn seeded(seed: u64) -> Self {
        let mut sm = SplitMix64::new(seed);
        let s = [sm.next_u64(), sm.next_u64(), sm.next_u64(), sm.next_u64()];
        let mut x = Self { s };
        if x.s == [0; 4] {
            x.s[0] = 1;
        }
        x
    }
    pub fn next_u64(&mut self) -> u64 {
        let result = (self.s[1].wrapping_mul(5)).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

pub const SCENARIOS: [&str; 11] = [
    "clean",
    "missing",
    "zeroed",
    "overflow",
    "corrupt",
    "out_of_order",
    "too_rapid",
    "infrequent",
    "delayed",
    "coordination",
    "degradation",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Throughput,
    Latency,
    Counter,
}
pub struct SeriesDef {
    pub name: &'static str,
    pub kind: Kind,
    pub id: u64,
}
pub fn series_defs() -> Vec<SeriesDef> {
    let names: [(&str, Kind); 8] = [
        ("api.throughput{a}", Kind::Throughput),
        ("api.throughput{b}", Kind::Throughput),
        ("api.throughput{c}", Kind::Throughput),
        ("payment.throughput{a}", Kind::Throughput),
        ("payment.throughput{b}", Kind::Throughput),
        ("payment.throughput{c}", Kind::Throughput),
        ("fraud.latency_ms{a}", Kind::Latency),
        ("payment.requests_total{a}", Kind::Counter),
    ];
    names
        .iter()
        .map(|(name, kind)| SeriesDef {
            name,
            kind: *kind,
            id: fnv1a_64(name.as_bytes()),
        })
        .collect()
}

pub fn make_table(defs: &[SeriesDef]) -> ThresholdTable {
    let mut d = Config::default();
    d.min_value = 0.0;
    d.max_value = 1000.0;
    d.max_step = 60.0;
    // other defaults already match spec: interval 1e9, budget 10, window 1e9, global 10000,
    // sample_keep 4, infrequent 3, lag_min 200, lag_tol 100, shift 3, staleness 3, is_counter false
    let mut per_series = Vec::new();
    for def in defs {
        if def.name == "payment.requests_total{a}" {
            let mut c = d.clone();
            c.is_counter = true;
            c.max_value = 1_000_000.0;
            c.max_step = f64::INFINITY;
            c.min_value = 0.0;
            per_series.push((def.id, c));
        } else if def.name == "fraud.latency_ms{a}" {
            let mut c = d.clone();
            c.max_value = 5000.0;
            c.max_step = 200.0;
            per_series.push((def.id, c));
        }
    }
    ThresholdTable {
        version: 1,
        cold_enabled: false,
        defaults: d,
        per_series,
        rep_map: Vec::new(),
        clusters: Vec::new(),
    }
}

fn sample_line(
    series: u64,
    event_ns: i64,
    arrival_ns: i64,
    seq: u64,
    value: f64,
    version: u32,
) -> String {
    serde_json::to_string(&json!({"type":"sample","series":series.to_string(),"event_ns":event_ns,"arrival_ns":arrival_ns,"seq":seq,"value":value,"version":version})).unwrap()
}

#[derive(Clone, Debug, PartialEq)]
pub struct TruthEntry {
    pub hazard: String,
    pub flag: u16,
    pub series: u64,
    pub start_ns: i64,
    pub end_ns: i64,
    pub path: String,
    pub derived: bool,
}
impl TruthEntry {
    fn json(&self) -> String {
        serde_json::to_string(&json!({"hazard":self.hazard,"flag":self.flag,"series":self.series.to_string(),"start_ns":self.start_ns,"end_ns":self.end_ns,"path":self.path,"derived":self.derived})).unwrap()
    }
}

pub fn truth_for(scenario: &str, defs: &[SeriesDef]) -> Vec<TruthEntry> {
    let subj = defs[0].id;
    let counter = defs[7].id;
    let e =
        |hazard: &str, flag: u16, series: u64, start_s: i64, last_s: i64, path: &str| TruthEntry {
            hazard: hazard.into(),
            flag,
            series,
            start_ns: start_s * 1_000_000_000,
            end_ns: (last_s + 1) * 1_000_000_000,
            path: path.into(),
            derived: false,
        };
    match scenario {
        "clean" => vec![],
        "missing" => vec![e("missing", 0, subj, 30, 69, "hot")],
        "zeroed" => vec![e("zeroed", 1, subj, 30, 69, "cold")],
        "overflow" => vec![
            e("overflowed", 2, counter, 30, 30, "hot"),
            e("corrupt", 3, counter, 31, 31, "hot"),
        ],
        "corrupt" => vec![e("corrupt", 3, subj, 30, 31, "hot")],
        "out_of_order" => vec![e("out_of_order", 4, subj, 30, 30, "hot")],
        "too_rapid" => vec![e("too_rapid", 5, subj, 30, 30, "hot")],
        "infrequent" => vec![e("infrequent", 6, subj, 30, 60, "hot")],
        "delayed" => vec![e("delayed", 7, subj, 30, 69, "hot")],
        "coordination" => vec![e("coordination", 8, subj, 30, 69, "cold")],
        "degradation" => vec![e("degradation", 9, subj, 30, 69, "cold")],
        _ => vec![],
    }
}

pub struct Generated {
    pub input: Vec<String>,
    pub truth: Vec<String>,
    pub expected: Vec<String>,
}

pub fn generate(scenario: &str, seed: u64, duration: u64) -> Result<Generated, String> {
    if !SCENARIOS.contains(&scenario) {
        return Err(format!("unknown scenario {scenario}"));
    }
    let defs = series_defs();
    let table = make_table(&defs);
    let mut input: Vec<String> = vec![format!(
        r#"{{"type":"publish","table":{}}}"#,
        plausibility_core::table_to_json(&table)
    )];
    // Per-series RNGs: re-seed SplitMix64 from seed ^ idx*GOLDEN, draw 4 words for xoshiro.
    let mut rngs: Vec<Xoshiro256StarStar> = (0..defs.len())
        .map(|i| Xoshiro256StarStar::seeded(seed ^ (i as u64).wrapping_mul(GOLDEN)))
        .collect();
    let mut counter_cur: Vec<i64> = vec![1000; defs.len()];
    let subj_idx = if scenario == "overflow" { 7 } else { 0 };

    for s in 0..duration as i64 {
        for (idx, def) in defs.iter().enumerate() {
            let is_subj = idx == subj_idx;
            // suppression
            if is_subj {
                if scenario == "missing" && (30..=69).contains(&s) {
                    continue;
                }
                if scenario == "infrequent"
                    && (30..=69).contains(&s)
                    && ![30, 40, 50, 60].contains(&s)
                {
                    continue;
                }
            }
            let mut lag_ms: i64 = 20;
            let mut version: u32 = 1;
            if is_subj {
                match scenario {
                    "delayed" if (30..=69).contains(&s) => lag_ms = 20 + (s - 30) * 49,
                    "degradation" if (30..=69).contains(&s) => lag_ms = 45 + (s - 30) * 2,
                    "coordination" if s >= 30 => version = 2,
                    _ => {}
                }
            }
            // too_rapid burst
            if is_subj && scenario == "too_rapid" && s == 30 {
                for k in 0..50i64 {
                    let v = 100 + (rngs[idx].next_u64() % 21) as i64 - 10;
                    let ev = 30_000_000_000 + k * 20_000_000;
                    input.push(sample_line(
                        def.id,
                        ev,
                        ev + 20_000_000,
                        30 * 50 + k as u64,
                        v as f64,
                        version,
                    ));
                }
                continue;
            }
            let event = s * 1_000_000_000;
            let mut value: f64 = match def.kind {
                Kind::Throughput => (100 + (rngs[idx].next_u64() % 21) as i64 - 10) as f64,
                Kind::Latency => (45 + (rngs[idx].next_u64() % 11) as i64 - 5) as f64,
                Kind::Counter => {
                    // draw increment even on injection seconds for determinism, then override if needed
                    let inc = 20 + (rngs[idx].next_u64() % 7) as i64 - 3;
                    if is_subj && scenario == "overflow" {
                        if s == 30 {
                            counter_cur[idx] = 900;
                            900.0
                        } else if s == 31 {
                            counter_cur[idx] = 2_000_000;
                            2_000_000.0
                        } else if s == 32 {
                            counter_cur[idx] = 1000 + inc;
                            counter_cur[idx] as f64
                        } else {
                            counter_cur[idx] += inc;
                            counter_cur[idx] as f64
                        }
                    } else {
                        counter_cur[idx] += inc;
                        counter_cur[idx] as f64
                    }
                }
            };
            if is_subj {
                match scenario {
                    "zeroed" if (30..=69).contains(&s) => value = 0.0,
                    "corrupt" if s == 30 => value = 500.0,
                    "corrupt" if s == 31 => value = 40.0,
                    _ => {}
                }
            }
            input.push(sample_line(
                def.id,
                event,
                event + lag_ms * 1_000_000,
                s as u64,
                value,
                version,
            ));
            if is_subj && scenario == "out_of_order" && s == 30 {
                let v2 = 100 + (rngs[idx].next_u64() % 21) as i64 - 10;
                input.push(sample_line(
                    def.id,
                    29_000_000_000,
                    30_500_000_000,
                    29,
                    v2 as f64,
                    version,
                ));
            }
        }
        input.push(
            serde_json::to_string(&json!({"type":"tick","now_ns":(s + 1) * 1_000_000_000}))
                .unwrap(),
        );
    }
    // Final tick: +1s past the last tick (flushes pending windows). A +5s tick
    // would fire spurious MISSING for every series after the run ends, breaking
    // the clean fp_rate == 0.0 invariant.
    input.push(
        serde_json::to_string(
            &json!({"type":"tick","now_ns":(duration as i64 + 1) * 1_000_000_000}),
        )
        .unwrap(),
    );

    let truth = truth_for(scenario, &defs)
        .iter()
        .map(|t| t.json())
        .collect();
    let expected = run_filter(&input)?;
    Ok(Generated {
        input,
        truth,
        expected,
    })
}

pub fn run_filter(input: &[String]) -> Result<Vec<String>, String> {
    let mut f = Filter::new(64, ThresholdTable::default());
    let mut expected = Vec::new();
    for line in input {
        let mut recs: Vec<Record> = Vec::new();
        f.process_line(line, &mut recs)?;
        for r in &recs {
            expected.push(record_to_json(r));
        }
    }
    Ok(expected)
}

fn record_time(r: &Record) -> i64 {
    // ADR 12: missing -> deadline (event_ns); others -> arrival_ns. Dedup handled
    // by span check in `in_window`.
    match &r.kind {
        RecordKind::Value(None) => r.event_ns,
        _ => r.arrival_ns,
    }
}
fn in_window(r: &Record, start: i64, end_plus_grace: i64) -> bool {
    if let RecordKind::Dedup { run, .. } = &r.kind {
        // span [first,last] intersects [start, end+grace]
        return run.first_event_ns <= end_plus_grace && run.last_event_ns >= start;
    }
    let t = record_time(r);
    t >= start && t <= end_plus_grace
}
fn accounted(r: &Record) -> u64 {
    // ADR 12: record accounts for 1+suppressed; missing counts as one (suppressed 0).
    1 + r.suppressed as u64
}

pub fn score(input: &[String], expected: &[String], truth: &[String]) -> Result<Value, String> {
    // Parse truth
    let mut entries: Vec<TruthEntry> = Vec::new();
    for line in truth {
        let v: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        entries.push(TruthEntry {
            hazard: v["hazard"].as_str().unwrap_or("").into(),
            flag: v["flag"].as_u64().unwrap_or(0) as u16,
            series: v["series"]
                .as_str()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0),
            start_ns: v["start_ns"].as_i64().unwrap_or(0),
            end_ns: v["end_ns"].as_i64().unwrap_or(0),
            path: v["path"].as_str().unwrap_or("").into(),
            derived: v["derived"].as_bool().unwrap_or(false),
        });
    }
    // Grace: 3 * largest expected_interval among injection series, from publish table.
    let mut intervals: BTreeMap<u64, i64> = BTreeMap::new();
    if let Some(first) = input.first() {
        if let Ok(v) = serde_json::from_str::<Value>(first) {
            if let Some(table) = v.get("table") {
                if let Ok(t) = plausibility_core::table_from_json(
                    &serde_json::to_string(table).map_err(|e| e.to_string())?,
                ) {
                    for (id, cfg) in &t.per_series {
                        intervals.insert(*id, cfg.expected_interval_ns);
                    }
                    intervals.insert(u64::MAX, t.defaults.expected_interval_ns);
                }
            }
        }
    }
    let grace = entries
        .iter()
        .map(|e| {
            let iv = intervals
                .get(&e.series)
                .copied()
                .unwrap_or_else(|| intervals.get(&u64::MAX).copied().unwrap_or(1_000_000_000));
            3 * iv
        })
        .max()
        .unwrap_or(0);

    // Parse expected records
    let mut records: Vec<Record> = Vec::new();
    for line in expected {
        records.push(record_from_json(line)?);
    }

    let mut detections = Vec::new();
    for e in &entries {
        let bit = 1u16 << e.flag;
        let mut first: Option<i64> = None;
        for r in &records {
            if r.series != e.series || r.flags & bit == 0 {
                continue;
            }
            if in_window(r, e.start_ns, e.end_ns + grace) {
                first = Some(record_time(r));
                break;
            }
        }
        detections.push(
            json!({"hazard": e.hazard, "flag": e.flag, "series": e.series.to_string(),
            "start_ns": e.start_ns, "end_ns": e.end_ns, "path": e.path, "derived": e.derived,
            "detected": first.is_some(), "time_to_detect_ns": first.map(|t| t - e.start_ns)}),
        );
    }
    // False positives
    let mut flagged: u64 = 0;
    let mut total: u64 = 0;
    let total_records = records.len();
    for r in &records {
        let active = entries
            .iter()
            .any(|e| e.series == r.series && in_window(r, e.start_ns, e.end_ns + grace));
        if active {
            continue;
        }
        let n = accounted(r);
        total += n;
        if r.flags & 0x03FF != 0 {
            flagged += n;
        }
    }
    let fp_rate = if total == 0 {
        0.0
    } else {
        flagged as f64 / total as f64
    };
    let total_samples: u64 = records.iter().map(accounted).sum();
    Ok(
        json!({"detections": detections, "fp_rate": fp_rate, "flagged_samples": flagged,
        "non_injection_samples": total, "total_records": total_records, "total_samples": total_samples,
        "grace_ns": grace}),
    )
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
fn write_lines(path: &Path, lines: &[String]) -> std::io::Result<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    let mut s = String::new();
    for l in lines {
        s.push_str(l);
        s.push('\n');
    }
    fs::write(path, s)
}
fn line_count(path: &Path) -> usize {
    fs::read_to_string(path)
        .map(|s| s.lines().count())
        .unwrap_or(0)
}

pub struct GenResult {
    pub score: Value,
    pub input_path: PathBuf,
    pub truth_path: PathBuf,
    pub expected_path: PathBuf,
}

pub fn gen_to(scenario: &str, seed: u64, duration: u64, out: &Path) -> Result<GenResult, String> {
    let g = generate(scenario, seed, duration)?;
    let score = score(&g.input, &g.expected, &g.truth)?;
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    write_lines(&out.join("input.jsonl"), &g.input).map_err(|e| e.to_string())?;
    write_lines(&out.join("truth.jsonl"), &g.truth).map_err(|e| e.to_string())?;
    write_lines(&out.join("expected.jsonl"), &g.expected).map_err(|e| e.to_string())?;
    Ok(GenResult {
        score,
        input_path: out.join("input.jsonl"),
        truth_path: out.join("truth.jsonl"),
        expected_path: out.join("expected.jsonl"),
    })
}

pub fn gen_all(seed: u64, duration: u64, out: &Path) -> Result<Vec<Value>, String> {
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for sc in SCENARIOS {
        let dir = out.join(sc);
        let r = gen_to(sc, seed, duration, &dir)?;
        let row = json!({"scenario": sc, "seed": seed, "duration_s": duration,
            "input_sha256": sha256_hex(&fs::read(&r.input_path).map_err(|e| e.to_string())?),
            "truth_sha256": sha256_hex(&fs::read(&r.truth_path).map_err(|e| e.to_string())?),
            "expected_sha256": sha256_hex(&fs::read(&r.expected_path).map_err(|e| e.to_string())?),
            "input_records": line_count(&r.input_path), "expected_records": line_count(&r.expected_path),
            "truth_records": line_count(&r.truth_path)});
        rows.push(row);
    }
    fs::write(
        out.join("manifest.json"),
        serde_json::to_string_pretty(&rows).unwrap() + "\n",
    )
    .map_err(|e| e.to_string())?;
    let mut csv = String::from("scenario,seed,duration_s,input_sha256,truth_sha256,expected_sha256,input_records,expected_records,truth_records\n");
    for r in &rows {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{}\n",
            r["scenario"],
            r["seed"],
            r["duration_s"],
            r["input_sha256"],
            r["truth_sha256"],
            r["expected_sha256"],
            r["input_records"],
            r["expected_records"],
            r["truth_records"]
        ));
    }
    fs::write(out.join("manifest.csv"), csv).map_err(|e| e.to_string())?;
    Ok(rows)
}

pub fn do_verify(out: &Path) -> Result<(), String> {
    let manifest: Vec<Value> = serde_json::from_str(
        &fs::read_to_string(out.join("manifest.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let hot = [
        "missing",
        "overflow",
        "corrupt",
        "out_of_order",
        "too_rapid",
        "infrequent",
        "delayed",
    ];
    for row in &manifest {
        let sc: &str = row["scenario"].as_str().unwrap_or("");
        let seed = row["seed"].as_u64().unwrap_or(42);
        let dur = row["duration_s"].as_u64().unwrap_or(120);
        let tmp = std::env::temp_dir().join(format!(
            "plausibility-sim-verify-{}-{sc}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let r = gen_to(sc, seed, dur, &tmp)?;
        for (key, path) in [
            ("input_sha256", &r.input_path),
            ("truth_sha256", &r.truth_path),
            ("expected_sha256", &r.expected_path),
        ] {
            let got = sha256_hex(&fs::read(path).map_err(|e| e.to_string())?);
            if got != row[key].as_str().unwrap_or("") {
                return Err(format!("verify {sc}: {key} mismatch {got} != {}", row[key]));
            }
        }
        for (key, path) in [
            ("input_records", &r.input_path),
            ("expected_records", &r.expected_path),
            ("truth_records", &r.truth_path),
        ] {
            if line_count(path) as u64 != row[key].as_u64().unwrap_or(u64::MAX) {
                return Err(format!("verify {sc}: {key} mismatch"));
            }
        }
        if hot.contains(&sc) {
            for d in r.score["detections"].as_array().unwrap_or(&vec![]) {
                // overflow second entry is corrupt (hot) - require all hot detections
                if !d["detected"].as_bool().unwrap_or(false) {
                    return Err(format!("verify {sc}: hazard {} not detected", d["hazard"]));
                }
            }
        }
        if sc == "clean" && r.score["fp_rate"].as_f64() != Some(0.0) {
            return Err(format!(
                "verify clean: fp_rate {} != 0.0",
                r.score["fp_rate"]
            ));
        }
        let _ = fs::remove_dir_all(&tmp);
    }
    Ok(())
}

fn parse_opt(args: &[String], name: &str) -> Option<u64> {
    args.windows(2)
        .find(|w| w[0] == name)
        .and_then(|w| w[1].parse().ok())
}
fn parse_opt_path(args: &[String], name: &str) -> Option<PathBuf> {
    args.windows(2)
        .find(|w| w[0] == name)
        .map(|w| PathBuf::from(&w[1]))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let res: Result<(), String> = (|| {
        match args.first().map(|s| s.as_str()) {
            Some("gen") => {
                let sc = args.get(1).ok_or("gen <scenario>")?;
                let seed = parse_opt(&args, "--seed").unwrap_or(42);
                let dur = parse_opt(&args, "--duration-s").unwrap_or(120);
                let out = parse_opt_path(&args, "--out")
                    .unwrap_or_else(|| PathBuf::from("corpus").join(sc));
                let r = gen_to(sc, seed, dur, &out)?;
                println!("{}", serde_json::to_string_pretty(&r.score).unwrap());
            }
            Some("gen-all") => {
                let seed = parse_opt(&args, "--seed").unwrap_or(42);
                let dur = parse_opt(&args, "--duration-s").unwrap_or(120);
                let out = parse_opt_path(&args, "--out").unwrap_or_else(|| PathBuf::from("corpus"));
                let _rows = gen_all(seed, dur, &out)?;
                println!(
                    "generated {} scenarios under {}",
                    SCENARIOS.len(),
                    out.display()
                );
            }
            Some("score") => {
                let input_p = Path::new(args.get(1).ok_or("score <input> <expected> <truth>")?);
                let exp_p = Path::new(args.get(2).ok_or("score <input> <expected> <truth>")?);
                let truth_p = Path::new(args.get(3).ok_or("score <input> <expected> <truth>")?);
                let input: Vec<String> = fs::read_to_string(input_p)
                    .map_err(|e| e.to_string())?
                    .lines()
                    .map(|s| s.to_string())
                    .collect();
                let recomputed = run_filter(&input)?;
                let provided: Vec<String> = fs::read_to_string(exp_p)
                    .map_err(|e| e.to_string())?
                    .lines()
                    .map(|s| s.to_string())
                    .collect();
                if recomputed != provided {
                    return Err("recomputed expected != provided expected file".into());
                }
                let truth: Vec<String> = fs::read_to_string(truth_p)
                    .map_err(|e| e.to_string())?
                    .lines()
                    .map(|s| s.to_string())
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&score(&input, &provided, &truth)?).unwrap()
                );
            }
            Some("verify") => {
                let out = parse_opt_path(&args, "--out").unwrap_or_else(|| PathBuf::from("corpus"));
                do_verify(&out)?;
                println!("verify ok");
            }
            _ => return Err("usage: plausibility-sim <gen|gen-all|score|verify> ...".into()),
        }
        Ok(())
    })();
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "plausibility-sim-test-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn prng_deterministic_and_fnv() {
        let mut a = Xoshiro256StarStar::seeded(42);
        let mut b = Xoshiro256StarStar::seeded(42);
        for _ in 0..10 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        assert_eq!(fnv1a_64(b"a"), fnv1a_64(b"a"));
    }

    #[test]
    fn determinism_byte_identical() {
        let g1 = generate("delayed", 42, 120).unwrap();
        let g2 = generate("delayed", 42, 120).unwrap();
        assert_eq!(g1.input, g2.input);
        assert_eq!(g1.truth, g2.truth);
        assert_eq!(g1.expected, g2.expected);
        let d1 = tmp("det1");
        let d2 = tmp("det2");
        gen_to("missing", 7, 120, &d1).unwrap();
        gen_to("missing", 7, 120, &d2).unwrap();
        for f in ["input.jsonl", "truth.jsonl", "expected.jsonl"] {
            assert_eq!(
                fs::read(d1.join(f)).unwrap(),
                fs::read(d2.join(f)).unwrap(),
                "{f}"
            );
        }
    }

    #[test]
    fn first_line_publish_v1() {
        let g = generate("clean", 42, 120).unwrap();
        assert!(
            g.input[0].starts_with(r#"{"type":"publish","table":{"version":1"#),
            "{}",
            g.input[0]
        );
    }

    #[test]
    fn clean_no_flags_fp_zero() {
        let g = generate("clean", 42, 120).unwrap();
        for line in &g.expected {
            let r = record_from_json(line).unwrap();
            assert_eq!(r.flags & 0x03FF, 0, "{line}");
        }
        let s = score(&g.input, &g.expected, &g.truth).unwrap();
        assert_eq!(s["fp_rate"].as_f64(), Some(0.0));
        assert_eq!(s["detections"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn hot_hazards_detected() {
        for sc in [
            "missing",
            "overflow",
            "corrupt",
            "out_of_order",
            "too_rapid",
            "infrequent",
            "delayed",
        ] {
            let g = generate(sc, 42, 120).unwrap();
            let s = score(&g.input, &g.expected, &g.truth).unwrap();
            for d in s["detections"].as_array().unwrap() {
                assert!(d["detected"].as_bool().unwrap(), "{sc}: {d}");
                assert!(d["time_to_detect_ns"].as_i64().unwrap() >= 0, "{sc}: {d}");
            }
        }
    }

    #[test]
    fn cold_hazards_no_hot_flag() {
        for (sc, flag) in [("zeroed", 1u16), ("coordination", 8), ("degradation", 9)] {
            let g = generate(sc, 42, 120).unwrap();
            for line in &g.expected {
                let r = record_from_json(line).unwrap();
                assert_eq!(r.flags & (1 << flag), 0, "{sc} flag {flag} in {line}");
            }
        }
    }

    #[test]
    fn too_rapid_summarised_suppressed() {
        let g = generate("too_rapid", 42, 120).unwrap();
        assert!(g.expected.iter().any(|l| {
            let r = record_from_json(l).unwrap();
            matches!(r.kind, RecordKind::Summary(_)) && r.suppressed > 0
        }));
    }

    #[test]
    fn truth_flags_match_bits() {
        // flag values are bit numbers 0..=9 per ADR 0002
        for sc in SCENARIOS {
            for t in truth_for(sc, &series_defs()) {
                assert!(t.flag <= 9, "{sc}");
            }
        }
    }

    #[test]
    fn scorer_grace_counts_flag_after_end() {
        // flag at end+grace (inclusive boundary) counts; construct synthetic records
        let input = vec![generate("clean", 42, 120).unwrap().input[0].clone()];
        let defs = series_defs();
        let truth = vec![truth_for("missing", &defs)[0].json()];
        // record at start+3s+1e9? missing end_ns=70e9, grace 3e9 => up to 73e9, use 72e9
        let rec = Record::value_record(
            defs[0].id,
            72_000_000_000,
            72_000_000_000,
            plausibility_core::Action::Annotate,
            1,
            0,
            0,
            0,
            1,
            None,
        );
        let exp = vec![record_to_json(&rec)];
        let s = score(&input, &exp, &truth).unwrap();
        assert!(s["detections"][0]["detected"].as_bool().unwrap());
    }
}
