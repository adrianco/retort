//! Hot-path filter: fixed-capacity open-addressing series table, integer-only
//! checks (EWMA uses arithmetic shift = floor division by a power of two),
//! windowed rung ladder, staleness, cluster lazy retire, cold flags.
//! No ZEROED/COORDINATION/DEGRADATION detection here: those arrive only via cold_flags.
//! Dropped rung-3 samples still update last_* (state tracks arrivals).
//! flush_into iterates slots in index order (documented, deterministic for a
//! given insertion history). retire_into uses the raw series id as given (no rep lookup).
use crate::config::Config;
use crate::json::parse;
use crate::record::{Record, RecordKind, RunInfo, Summary};
use crate::sample::Sample;
use crate::table::ThresholdTable;
use crate::verdict::{
    confidence_for_flags, Action, FLAGS_MASK_0_TO_9, FLAG_CORRUPT, FLAG_DELAYED, FLAG_INFREQUENT,
    FLAG_MISSING, FLAG_OUT_OF_ORDER, FLAG_OVERFLOW, FLAG_SUMMARISED, FLAG_TOO_RAPID,
    FLAG_UNCHECKED,
};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Stats {
    pub new_series_unchecked: u64,
    pub samples_seen: u64,
    pub records_emitted: u64,
    pub current_rung: u8,
}

#[derive(Debug, Clone)]
struct Slot {
    occupied: bool,
    series: u64,
    last_event_ns: Option<i64>,
    last_arrival_ns: Option<i64>,
    last_seq: Option<u64>,
    last_value: Option<f64>,
    lag_ewma_ms: Option<i64>,
    window_start_ns: Option<i64>,
    window_count: u32,
    rung: u8,
    sample_counter: u32,
    dropped_since_keep: u32,
    missing_reported: bool,
    // pending dedup run
    run_value: Option<f64>,
    run_count: u32,
    run_first_event_ns: i64,
    run_last_event_ns: i64,
    run_last_arrival_ns: i64,
    run_flags: u16,
    run_lag_ms: u32,
    // pending summary
    sum: f64,
    min: Option<f64>,
    max: Option<f64>,
    last: Option<f64>,
    sum_count: u32,
    sum_flags: u16,
    sum_lag_ms: u32,
    sketch: [u32; 2048],
}
impl Slot {
    fn new() -> Self {
        Self {
            occupied: false,
            series: 0,
            last_event_ns: None,
            last_arrival_ns: None,
            last_seq: None,
            last_value: None,
            lag_ewma_ms: None,
            window_start_ns: None,
            window_count: 0,
            rung: 0,
            sample_counter: 0,
            dropped_since_keep: 0,
            missing_reported: false,
            run_value: None,
            run_count: 0,
            run_first_event_ns: 0,
            run_last_event_ns: 0,
            run_last_arrival_ns: 0,
            run_flags: 0,
            run_lag_ms: 0,
            sum: 0.0,
            min: None,
            max: None,
            last: None,
            sum_count: 0,
            sum_flags: 0,
            sum_lag_ms: 0,
            sketch: [0; 2048],
        }
    }
    fn clear(&mut self) {
        *self = Self::new();
    }
}

pub struct Filter {
    max_series: usize,
    table: ThresholdTable,
    slots: Vec<Slot>,
    occupied_count: usize,
    global_window_start_ns: Option<i64>,
    global_count: u32,
    // Lower bound on every occupied series' staleness deadline. Only ever
    // decreases (and is reset to MAX on publish); if now < hint no series
    // can be overdue, so fire_staleness can skip the full slot scan.
    earliest_deadline_hint: i64,
    stats: Stats,
}

fn rung_for_count(count: u32, cfg: &Config) -> u8 {
    let b = if cfg.budget == 0 { 1 } else { cfg.budget };
    if count <= b {
        0
    } else if count <= b.saturating_mul(4) {
        1
    } else if count <= b.saturating_mul(16) {
        2
    } else {
        3
    }
}
fn sketch_bucket(v: f64) -> usize {
    if v.is_nan() {
        return 2;
    }
    if v.is_infinite() {
        return 3;
    }
    if v == 0.0 {
        return 0;
    }
    if v < 0.0 {
        return 1;
    }
    let bits = v.to_bits();
    let e = ((bits >> 52) & 0x7FF) as usize;
    let m3 = ((bits >> 49) & 0x7) as usize;
    (e * 8 + m3) % 2048
}
fn deadline(last_arrival: i64, cfg: &Config) -> i64 {
    let add = i128::from(cfg.staleness_factor) * i128::from(cfg.expected_interval_ns);
    let d = i128::from(last_arrival) + add;
    if d > i64::MAX as i128 {
        i64::MAX
    } else if d < i64::MIN as i128 {
        i64::MIN
    } else {
        d as i64
    }
}

impl Filter {
    pub fn new(max_series: usize, table: ThresholdTable) -> Self {
        Self {
            max_series,
            table,
            slots: vec![Slot::new(); max_series],
            occupied_count: 0,
            global_window_start_ns: None,
            global_count: 0,
            earliest_deadline_hint: i64::MAX,
            stats: Stats::default(),
        }
    }
    pub fn publish(&mut self, table: ThresholdTable) {
        self.table = table;
        self.earliest_deadline_hint = i64::MAX; // new deadlines may be earlier
    } // state intentionally not cleared
    pub fn stats(&self) -> Stats {
        let mut s = self.stats.clone();
        s.current_rung = self
            .slots
            .iter()
            .filter(|s| s.occupied)
            .map(|s| s.rung)
            .max()
            .unwrap_or(0);
        s
    }
    // --- helpers ---
    fn hash(&self, series: u64) -> usize {
        if self.slots.is_empty() {
            return 0;
        }
        let h = series.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ((h >> 32) as usize) % self.slots.len()
    }
    fn find(&self, series: u64) -> Option<usize> {
        if self.slots.is_empty() {
            return None;
        }
        let mut i = self.hash(series);
        for _ in 0..self.slots.len() {
            let s = &self.slots[i];
            if !s.occupied {
                return None;
            }
            if s.series == series {
                return Some(i);
            }
            i = (i + 1) % self.slots.len();
        }
        None
    }
    fn insert(&mut self, series: u64) -> Option<usize> {
        if self.slots.is_empty() || self.occupied_count >= self.slots.len() {
            return None;
        }
        let mut i = self.hash(series);
        for _ in 0..self.slots.len() {
            if !self.slots[i].occupied {
                self.slots[i].occupied = true;
                self.slots[i].series = series;
                self.occupied_count += 1;
                return Some(i);
            }
            i = (i + 1) % self.slots.len();
        }
        None
    }
    fn push(&mut self, out: &mut Vec<Record>, r: Record) {
        self.stats.records_emitted += 1;
        out.push(r);
    }
    fn cold_flags_for(&self, e: u64, arrival_ns: i64) -> (u16, bool) {
        // returns (flags to OR in, has_entry)
        if !self.table.cold_enabled {
            return (0, false);
        }
        if let Ok(i) = self.table.per_series.binary_search_by_key(&e, |(s, _)| *s) {
            let cfg = &self.table.per_series[i].1;
            if cfg.cold_valid_until_ns == 0 || arrival_ns <= cfg.cold_valid_until_ns {
                return (cfg.cold_flags & FLAGS_MASK_0_TO_9, true);
            }
        }
        (FLAG_UNCHECKED, false)
    }
    fn flush_slot_pending(&mut self, idx: usize, out: &mut Vec<Record>) -> usize {
        let before = out.len();
        // Take pending state out by copying scalars, then reset.
        let (run_value, run_count, run_first, run_last, run_arrival, run_flags, run_lag) = {
            let s = &self.slots[idx];
            (
                s.run_value,
                s.run_count,
                s.run_first_event_ns,
                s.run_last_event_ns,
                s.run_last_arrival_ns,
                s.run_flags,
                s.run_lag_ms,
            )
        };
        let (
            sum_count,
            sum,
            min,
            max,
            last,
            sum_flags,
            sum_lag,
            sketch,
            rung,
            series,
            last_event,
            last_arrival,
        ) = {
            let s = &self.slots[idx];
            (
                s.sum_count,
                s.sum,
                s.min,
                s.max,
                s.last,
                s.sum_flags,
                s.sum_lag_ms,
                s.sketch,
                s.rung,
                s.series,
                s.last_event_ns,
                s.last_arrival_ns,
            )
        };
        if run_count > 0 {
            if let Some(v) = run_value {
                let flags = run_flags | FLAG_SUMMARISED;
                self.push(
                    out,
                    Record {
                        series,
                        event_ns: run_last,
                        arrival_ns: run_arrival,
                        action: Action::Dedup,
                        confidence: confidence_for_flags(flags),
                        flags,
                        suppressed: run_count.saturating_sub(1),
                        lag_ms: run_lag,
                        rung,
                        threshold_version: self.table.version,
                        kind: RecordKind::Dedup {
                            value: v,
                            run: RunInfo {
                                count: run_count,
                                first_event_ns: run_first,
                                last_event_ns: run_last,
                            },
                        },
                    },
                );
            }
        }
        if sum_count > 0 {
            let flags = sum_flags | FLAG_SUMMARISED;
            self.push(
                out,
                Record {
                    series,
                    event_ns: last_event.unwrap_or(0),
                    arrival_ns: last_arrival.unwrap_or(0),
                    action: Action::Summarise,
                    confidence: confidence_for_flags(flags),
                    flags,
                    suppressed: sum_count.saturating_sub(1),
                    lag_ms: sum_lag,
                    rung,
                    threshold_version: self.table.version,
                    kind: RecordKind::Summary(Summary {
                        count: sum_count,
                        sum,
                        min: min.unwrap_or(0.0),
                        max: max.unwrap_or(0.0),
                        last: last.unwrap_or(0.0),
                        sketch: sketch.to_vec(),
                    }),
                },
            );
        }
        let s = &mut self.slots[idx];
        s.run_value = None;
        s.run_count = 0;
        s.run_flags = 0;
        s.run_lag_ms = 0;
        s.run_first_event_ns = 0;
        s.run_last_event_ns = 0;
        s.run_last_arrival_ns = 0;
        s.sum = 0.0;
        s.min = None;
        s.max = None;
        s.last = None;
        s.sum_count = 0;
        s.sum_flags = 0;
        s.sum_lag_ms = 0;
        s.sketch = [0; 2048];
        out.len() - before
    }
    fn fire_staleness(&mut self, now_ns: i64, out: &mut Vec<Record>) -> usize {
        if now_ns < self.earliest_deadline_hint {
            return 0;
        }
        let before = out.len();
        for idx in 0..self.slots.len() {
            let (series, last_arrival, reported) = {
                let s = &self.slots[idx];
                if !s.occupied {
                    continue;
                }
                (s.series, s.last_arrival_ns, s.missing_reported)
            };
            let Some(last_arrival) = last_arrival else {
                continue;
            };
            if reported {
                continue;
            }
            let (cfg, _) = self.table.resolve(series);
            let dl = deadline(last_arrival, &cfg);
            if dl <= now_ns {
                let (cold, _) = self.cold_flags_for(series, now_ns);
                let flags = FLAG_MISSING | cold;
                let rung = self.slots[idx].rung;
                self.push(
                    out,
                    Record::value_record(
                        series,
                        dl,
                        now_ns,
                        Action::Annotate,
                        flags,
                        0,
                        0,
                        rung,
                        self.table.version,
                        None,
                    ),
                );
                self.slots[idx].missing_reported = true;
            }
        }
        // Recompute the true minimum deadline among unreported series so
        // the hint gate is effective again until the next deadline passes.
        let mut min_dl = i64::MAX;
        for s in self.slots.iter() {
            if s.occupied && !s.missing_reported {
                if let Some(la) = s.last_arrival_ns {
                    let (cfg, _) = self.table.resolve(s.series);
                    min_dl = min_dl.min(deadline(la, &cfg));
                }
            }
        }
        self.earliest_deadline_hint = min_dl;
        out.len() - before
    }

    pub fn process_line(&mut self, line: &str, out: &mut Vec<Record>) -> Result<usize, String> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return Err("empty line".into());
        }
        let j = parse(trimmed)?;
        let ty = j
            .get("type")
            .and_then(|v| v.as_str())
            .ok_or("missing type")?;
        match ty {
            "sample" => {
                let s = Sample::from_json(&j)?;
                let before = out.len();
                self.observe_into(&s, out);
                Ok(out.len() - before)
            }
            "tick" => {
                let now = j
                    .get("now_ns")
                    .and_then(|v| v.as_i64())
                    .ok_or("tick.now_ns must be an integer")?;
                let before = out.len();
                self.tick_into(now, out);
                Ok(out.len() - before)
            }
            "publish" => {
                let t = match j.get("table") {
                    Some(v) => ThresholdTable::from_json(v)?,
                    None => return Err("publish missing table".into()),
                };
                self.publish(t);
                Ok(0)
            }
            _ => Err(format!("unknown line type {ty}")),
        }
    }

    pub fn observe_into(&mut self, sample: &Sample, out: &mut Vec<Record>) -> usize {
        let before = out.len();
        self.stats.samples_seen += 1;
        // (1) staleness for all series
        self.fire_staleness(sample.arrival_ns, out);
        // (2) cluster lazy retire
        let e = self.table.rep(sample.series);
        if e != sample.series {
            if let Some(idx) = self.find(sample.series) {
                self.flush_slot_pending(idx, out);
                self.slots[idx].clear();
                self.occupied_count = self.occupied_count.saturating_sub(1);
            }
        }
        // (3) cap check
        let idx = if let Some(i) = self.find(e) {
            i
        } else if self.max_series == 0
            || self.slots.is_empty()
            || self.occupied_count >= self.slots.len()
        {
            self.stats.new_series_unchecked += 1;
            self.push(
                out,
                Record::value_record(
                    sample.series,
                    sample.event_ns,
                    sample.arrival_ns,
                    Action::Pass,
                    FLAG_UNCHECKED,
                    0,
                    0,
                    0,
                    self.table.version,
                    Some(sample.value),
                ),
            );
            return out.len() - before;
        } else {
            self.insert(e).expect("insert after capacity check")
        };
        let (cfg, has_entry) = self.table.resolve(e);
        // (4) checks using last_* state
        let mut flags: u16 = 0;
        let (last_event, last_arrival, last_seq, last_value, lag_ewma) = {
            let s = &self.slots[idx];
            (
                s.last_event_ns,
                s.last_arrival_ns,
                s.last_seq,
                s.last_value,
                s.lag_ewma_ms,
            )
        };
        let v = sample.value;
        if !v.is_finite() {
            flags |= FLAG_CORRUPT;
        }
        if v.is_finite() && (v < cfg.min_value || v > cfg.max_value) {
            flags |= FLAG_CORRUPT;
        }
        if cfg.is_counter {
            if let Some(lv) = last_value {
                if v < lv {
                    flags |= FLAG_OVERFLOW;
                }
            }
        }
        if let Some(lv) = last_value {
            if v.is_finite() && lv.is_finite() && (v - lv).abs() > cfg.max_step {
                flags |= FLAG_CORRUPT;
            }
        }
        if let (Some(seq), Some(ls)) = (sample.seq, last_seq) {
            if seq <= ls {
                flags |= FLAG_OUT_OF_ORDER;
            }
        }
        if let Some(le) = last_event {
            if sample.event_ns < le {
                flags |= FLAG_OUT_OF_ORDER;
            }
            let interval = sample.event_ns.wrapping_sub(le);
            if interval > 0
                && (interval as i128)
                    > (cfg.infrequent_factor as i128) * (cfg.expected_interval_ns as i128)
            {
                flags |= FLAG_INFREQUENT;
            }
        }
        let lag_ms_i64 = if sample.arrival_ns >= sample.event_ns {
            (sample.arrival_ns - sample.event_ns) / 1_000_000
        } else {
            0
        };
        let lag_ms = lag_ms_i64 as u32;
        match lag_ewma {
            None => {
                self.slots[idx].lag_ewma_ms = Some(lag_ms_i64);
            }
            Some(ewma) => {
                if (lag_ms_i64 as i64) > cfg.lag_min_ms as i64
                    && lag_ms_i64 > ewma + cfg.lag_tolerance_ms as i64
                {
                    flags |= FLAG_DELAYED;
                }
                let shift = cfg.lag_ewma_shift.min(63);
                // arithmetic shift == floor division by 2^shift
                self.slots[idx].lag_ewma_ms = Some(ewma + ((lag_ms_i64 - ewma) >> shift));
            }
        }
        let _ = last_arrival;
        let _ = has_entry;
        // Window roll for this series (flushes pending first)
        {
            let (ws, wc, rung) = {
                let s = &self.slots[idx];
                (s.window_start_ns, s.window_count, s.rung)
            };
            match ws {
                None => {
                    self.slots[idx].window_start_ns = Some(sample.arrival_ns);
                    self.slots[idx].window_count = 0;
                }
                Some(ws) => {
                    if cfg.window_ns > 0 && sample.arrival_ns >= ws.saturating_add(cfg.window_ns) {
                        self.flush_slot_pending(idx, out);
                        let target = rung_for_count(wc, &cfg);
                        let new_rung = if target < rung {
                            rung.saturating_sub(1)
                        } else {
                            target
                        };
                        self.slots[idx].rung = new_rung;
                        self.slots[idx].window_start_ns = Some(sample.arrival_ns);
                        self.slots[idx].window_count = 0;
                    }
                }
            }
            self.slots[idx].window_count += 1;
            let target = rung_for_count(self.slots[idx].window_count, &cfg);
            if target > self.slots[idx].rung {
                self.slots[idx].rung = target;
            }
        }
        // Global budget window
        {
            match self.global_window_start_ns {
                None => {
                    self.global_window_start_ns = Some(sample.arrival_ns);
                    self.global_count = 0;
                }
                Some(ws) => {
                    if cfg.window_ns > 0 && sample.arrival_ns >= ws.saturating_add(cfg.window_ns) {
                        self.global_window_start_ns = Some(sample.arrival_ns);
                        self.global_count = 0;
                    }
                }
            }
            self.global_count += 1;
            if self.global_count > cfg.global_budget {
                flags |= FLAG_TOO_RAPID;
            }
        }
        if self.slots[idx].rung > 0 {
            flags |= FLAG_TOO_RAPID;
        }
        // Cold flags (only when cold_enabled)
        if self.table.cold_enabled {
            if let Ok(i) = self.table.per_series.binary_search_by_key(&e, |(s, _)| *s) {
                let cc = &self.table.per_series[i].1;
                if cc.cold_valid_until_ns == 0 || sample.arrival_ns <= cc.cold_valid_until_ns {
                    flags |= cc.cold_flags & FLAGS_MASK_0_TO_9;
                } else {
                    flags |= FLAG_UNCHECKED;
                }
            } else {
                flags |= FLAG_UNCHECKED;
            }
        }
        // Dispatch by rung
        let rung = self.slots[idx].rung;
        match rung {
            0 => {
                let action = if flags & FLAGS_MASK_0_TO_9 != 0 {
                    Action::Annotate
                } else {
                    Action::Pass
                };
                self.push(
                    out,
                    Record::value_record(
                        sample.series,
                        sample.event_ns,
                        sample.arrival_ns,
                        action,
                        flags,
                        0,
                        lag_ms,
                        rung,
                        self.table.version,
                        Some(v),
                    ),
                );
            }
            1 => {
                let masked = flags & FLAGS_MASK_0_TO_9;
                let needs_new = {
                    let s = &self.slots[idx];
                    s.run_count == 0
                        || s.run_value
                            .map(|rv| rv.to_bits() != v.to_bits())
                            .unwrap_or(true)
                };
                if needs_new {
                    self.flush_slot_pending(idx, out);
                    let s = &mut self.slots[idx];
                    s.run_value = Some(v);
                    s.run_count = 1;
                    s.run_first_event_ns = sample.event_ns;
                    s.run_last_event_ns = sample.event_ns;
                    s.run_last_arrival_ns = sample.arrival_ns;
                    s.run_flags = masked;
                    s.run_lag_ms = lag_ms;
                } else {
                    let s = &mut self.slots[idx];
                    s.run_count += 1;
                    s.run_last_event_ns = sample.event_ns;
                    s.run_last_arrival_ns = sample.arrival_ns;
                    s.run_flags |= masked;
                    if lag_ms > s.run_lag_ms {
                        s.run_lag_ms = lag_ms;
                    }
                }
            }
            2 => {
                let s = &mut self.slots[idx];
                s.sum_count += 1;
                s.sum_flags |= flags & FLAGS_MASK_0_TO_9;
                if lag_ms > s.sum_lag_ms {
                    s.sum_lag_ms = lag_ms;
                }
                if v.is_finite() {
                    s.sum += v;
                    s.min = Some(match s.min {
                        Some(m) => m.min(v),
                        None => v,
                    });
                    s.max = Some(match s.max {
                        Some(m) => m.max(v),
                        None => v,
                    });
                    s.last = Some(v);
                }
                s.sketch[sketch_bucket(v)] += 1;
            }
            _ => {
                // rung 3 sample
                let keep = if cfg.sample_keep == 0 {
                    1
                } else {
                    cfg.sample_keep
                };
                self.slots[idx].sample_counter += 1;
                let counter = self.slots[idx].sample_counter;
                if counter % keep == 0 {
                    let suppressed = self.slots[idx].dropped_since_keep;
                    self.slots[idx].dropped_since_keep = 0;
                    self.push(
                        out,
                        Record::value_record(
                            sample.series,
                            sample.event_ns,
                            sample.arrival_ns,
                            Action::Sample,
                            flags,
                            suppressed,
                            lag_ms,
                            rung,
                            self.table.version,
                            Some(v),
                        ),
                    );
                } else {
                    self.slots[idx].dropped_since_keep += 1;
                }
            }
        }
        // Update last_* (always, even for dropped rung-3 samples)
        {
            let s = &mut self.slots[idx];
            s.last_event_ns = Some(sample.event_ns);
            s.last_arrival_ns = Some(sample.arrival_ns);
            if let Some(seq) = sample.seq {
                s.last_seq = Some(seq);
            }
            s.last_value = Some(v);
            s.missing_reported = false;
        }
        let dl = deadline(sample.arrival_ns, &cfg);
        if dl < self.earliest_deadline_hint {
            self.earliest_deadline_hint = dl;
        }
        out.len() - before
    }

    pub fn tick_into(&mut self, now_ns: i64, out: &mut Vec<Record>) -> usize {
        let before = out.len();
        self.fire_staleness(now_ns, out);
        // Flush pending run/summary whose window has ended; tick does not roll windows.
        let mut i = 0;
        while i < self.slots.len() {
            let (occupied, ws, rung) = {
                let s = &self.slots[i];
                (s.occupied, s.window_start_ns, s.rung)
            };
            if occupied && (rung == 1 || rung == 2) {
                if let Some(ws) = ws {
                    let (cfg, _) = self.table.resolve(self.slots[i].series);
                    if cfg.window_ns > 0 && now_ns >= ws.saturating_add(cfg.window_ns) {
                        self.flush_slot_pending(i, out);
                    }
                }
            }
            i += 1;
        }
        out.len() - before
    }
    pub fn flush_into(&mut self, out: &mut Vec<Record>) -> usize {
        let before = out.len();
        for i in 0..self.slots.len() {
            if self.slots[i].occupied {
                self.flush_slot_pending(i, out);
            }
        }
        out.len() - before
    }
    pub fn retire_into(&mut self, series: u64, out: &mut Vec<Record>) -> usize {
        // Raw series id, no rep lookup.
        if let Some(idx) = self.find(series) {
            let n = self.flush_slot_pending(idx, out);
            self.slots[idx].clear();
            self.occupied_count = self.occupied_count.saturating_sub(1);
            n
        } else {
            0
        }
    }
    // Convenience wrappers (allocation only here, not in *_into hot path)
    pub fn observe(&mut self, sample: &Sample) -> Vec<Record> {
        let mut out = Vec::new();
        self.observe_into(sample, &mut out);
        out
    }
    pub fn tick(&mut self, now_ns: i64) -> Vec<Record> {
        let mut out = Vec::new();
        self.tick_into(now_ns, &mut out);
        out
    }
    pub fn flush(&mut self) -> Vec<Record> {
        let mut out = Vec::new();
        self.flush_into(&mut out);
        out
    }
    pub fn retire(&mut self, series: u64) -> Vec<Record> {
        let mut out = Vec::new();
        self.retire_into(series, &mut out);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clean_pass() {
        let mut f = Filter::new(10, ThresholdTable::default());
        let out = f.observe(&Sample {
            series: 1,
            event_ns: 0,
            arrival_ns: 0,
            seq: None,
            value: 1.0,
            version: None,
        });
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].action, Action::Pass);
        assert_eq!(out[0].flags, 0);
        assert_eq!(out[0].confidence, 255);
    }
    #[test]
    fn nan_corrupt() {
        let mut f = Filter::new(10, ThresholdTable::default());
        let out = f.observe(&Sample {
            series: 1,
            event_ns: 0,
            arrival_ns: 0,
            seq: None,
            value: f64::NAN,
            version: None,
        });
        assert_eq!(out[0].flags & FLAG_CORRUPT, FLAG_CORRUPT);
    }
}
