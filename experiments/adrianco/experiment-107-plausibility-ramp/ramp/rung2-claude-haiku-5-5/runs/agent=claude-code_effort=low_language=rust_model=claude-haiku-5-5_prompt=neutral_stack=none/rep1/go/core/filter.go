package core

import (
	"errors"
	"math"
)

// Kind is a gauge or a monotonic counter (SPEC section 6).
type Kind uint8

const (
	Gauge Kind = iota
	Counter
)

// SeriesSpec is the per-series specification (SPEC section 6).
type SeriesSpec struct {
	Kind               Kind
	Min, Max           float64
	NonNegative        bool
	MaxStep            float64
	ExpectedIntervalNs int64
	MaxLagNs           int64
	Cold               bool
}

// DefaultSeriesSpec returns the defaults of SPEC section 6.
func DefaultSeriesSpec() SeriesSpec {
	return SeriesSpec{Kind: Gauge, Min: math.Inf(-1), Max: math.Inf(1)}
}

// Config is the global configuration (SPEC section 7).
type Config struct {
	MaxSeries        int
	WindowNs         int64
	Budget           uint64
	GlobalBudget     uint64
	SampleKeep       uint64
	GapMult          int64
	ThresholdVersion uint16
	DefaultSpec      SeriesSpec
}

// DefaultConfig returns the defaults of SPEC section 7.
func DefaultConfig() Config {
	return Config{
		MaxSeries:        100000,
		WindowNs:         1000000000,
		Budget:           100,
		GlobalBudget:     1000000,
		SampleKeep:       4,
		GapMult:          3,
		ThresholdVersion: 1,
		DefaultSpec:      DefaultSeriesSpec(),
	}
}

// Validate applies the rules of SPEC section 7.
func (c Config) Validate() error {
	switch {
	case c.MaxSeries < 1:
		return errors.New("max_series must be at least 1")
	case c.WindowNs <= 0:
		return errors.New("window_ns must be positive")
	case c.Budget < 1:
		return errors.New("budget must be at least 1")
	case c.GlobalBudget < 1:
		return errors.New("global_budget must be at least 1")
	case c.SampleKeep < 1:
		return errors.New("sample_keep must be at least 1")
	case c.GapMult < 1:
		return errors.New("gap_mult must be at least 1")
	}
	return nil
}

// Sample is one observed sample.
type Sample struct {
	Series    uint64
	EventNs   int64
	ArrivalNs int64
	HasSeq    bool
	Seq       uint64
	Value     float64
}

// Record is an output record (sample, run, summary, missing or unchecked).
type Record struct {
	Series  uint64
	TimeNs  int64
	EndNs   int64
	Value   float64
	Count   uint64
	Sum     float64
	Min     float64
	Max     float64
	Verdict Verdict
}

// agg is the aggregate of the samples a pending record stands for.
type agg struct {
	count    uint64
	sum      float64
	min      float64
	max      float64
	last     float64
	firstNs  int64
	lastNs   int64
	maxLagNs int64
	flags    uint16
	rung     uint8
	mode     uint8
}

func newAgg(value float64, arrival, lag int64, flags uint16, rung, mode uint8) agg {
	a := agg{
		sum:      0,
		min:      math.Inf(1),
		max:      math.Inf(-1),
		last:     value,
		firstNs:  arrival,
		lastNs:   arrival,
		maxLagNs: lag,
		rung:     rung,
		mode:     mode,
	}
	a.add(value, arrival, lag, flags)
	return a
}

func (a *agg) add(value float64, arrival, lag int64, flags uint16) {
	a.count = satAdd(a.count, 1)
	if isFinite(value) {
		a.sum += value
		if value < a.min {
			a.min = value
		}
		if value > a.max {
			a.max = value
		}
	}
	a.last = value
	a.lastNs = arrival
	if lag > a.maxLagNs {
		a.maxLagNs = lag
	}
	a.flags |= flags
}

type state struct {
	hasLast         bool
	lastEventNs     int64
	hasSeq          bool
	lastSeq         uint64
	hasValue        bool
	lastValue       float64
	reportedMissing bool

	windowInit  bool
	windowStart int64
	windowCount uint64
	rung        uint8
	sampleCtr   uint64

	hasRun  bool
	run     agg
	hasDrop bool
	dropped agg
}

type slot struct {
	used      bool
	key       uint64
	spec      SeriesSpec
	coldFlags uint16
	st        state
}

// Filter is the hot path. Not safe for concurrent use.
type Filter struct {
	cfg             Config
	slots           []slot
	occupied        int
	globalStarted   bool
	globalStart     int64
	globalCount     uint64
	UncheckedSeries uint64
	// coldValidUntil is the validity deadline of the installed table; hasTable
	// is false when no table is installed.
	hasTable       bool
	coldValidUntil int64
}

// ThresholdTable is a versioned, immutable table from the cold path (SPEC section 13).
type ThresholdTable struct {
	Version      uint16
	ValidUntilNs int64
	ColdFlags    []SeriesFlags
}

// SeriesFlags is one cold-path flag set for one series.
type SeriesFlags struct {
	Series uint64
	Flags  uint16
}

// coldFlags are the flags the cold path may set (SPEC section 13).
const coldFlags = FlagZeroed | FlagCorrupted | FlagCoordination | FlagDegradation

// InstallTable replaces the installed table as a whole (SPEC section 13).
func (f *Filter) InstallTable(t ThresholdTable) {
	for i := range f.slots {
		f.slots[i].coldFlags = 0
	}
	for _, e := range t.ColdFlags {
		if idx, ok := f.lookup(e.Series); ok {
			f.slots[idx].coldFlags = e.Flags & coldFlags
		}
	}
	f.cfg.ThresholdVersion = t.Version
	f.hasTable = true
	f.coldValidUntil = t.ValidUntilNs
}

// ClearTable removes the installed table: cold series become UNCHECKED.
func (f *Filter) ClearTable() {
	for i := range f.slots {
		f.slots[i].coldFlags = 0
	}
	f.hasTable = false
}

// ColdValidAt reports whether a cold result covers a sample arriving at now.
func (f *Filter) ColdValidAt(now int64) bool {
	return f.hasTable && now <= f.coldValidUntil
}

func (f *Filter) lookup(key uint64) (int, bool) {
	capacity := len(f.slots)
	start := int(splitmix64(key) % uint64(capacity))
	for i := 0; i < capacity; i++ {
		idx := (start + i) % capacity
		if !f.slots[idx].used {
			return 0, false
		}
		if f.slots[idx].key == key {
			return idx, true
		}
	}
	return 0, false
}

// NewFilter creates a filter with a fixed series table of cfg.MaxSeries slots.
func NewFilter(cfg Config) (*Filter, error) {
	if err := cfg.Validate(); err != nil {
		return nil, err
	}
	return &Filter{cfg: cfg, slots: make([]slot, cfg.MaxSeries)}, nil
}

// Register declares a series spec before its first sample. False if the table is full.
func (f *Filter) Register(series uint64, spec SeriesSpec) bool {
	idx, ok := f.findOrInsert(series)
	if !ok {
		return false
	}
	f.slots[idx].spec = spec
	return true
}

func splitmix64(x uint64) uint64 {
	x += 0x9E3779B97F4A7C15
	x = (x ^ (x >> 30)) * 0xBF58476D1CE4E5B9
	x = (x ^ (x >> 27)) * 0x94D049BB133111EB
	return x ^ (x >> 31)
}

func (f *Filter) findOrInsert(key uint64) (int, bool) {
	capacity := len(f.slots)
	start := int(splitmix64(key) % uint64(capacity))
	for i := 0; i < capacity; i++ {
		idx := (start + i) % capacity
		if !f.slots[idx].used {
			if f.occupied >= capacity {
				return 0, false
			}
			f.slots[idx] = slot{used: true, key: key, spec: f.cfg.DefaultSpec}
			f.occupied++
			return idx, true
		}
		if f.slots[idx].key == key {
			return idx, true
		}
	}
	return 0, false
}

func rungTarget(count, budget uint64) uint8 {
	switch {
	case count <= budget:
		return 0
	case count <= satMul(budget, 4):
		return 1
	case count <= satMul(budget, 16):
		return 2
	default:
		return 3
	}
}

func lagMs(lagNs int64) uint32 {
	ms := lagNs / 1000000
	switch {
	case ms <= 0:
		return 0
	case ms > math.MaxUint32:
		return math.MaxUint32
	default:
		return uint32(ms)
	}
}

func runAction(mode uint8) uint8 {
	if mode == 1 {
		return ActionDedup
	}
	return ActionSummarise
}

func makeRecord(thresholdVersion uint16, series uint64, a agg, act, rung uint8) Record {
	fl := a.flags
	if act == ActionDedup || act == ActionSummarise {
		fl |= FlagSummarised
	}
	suppressed := uint32(math.MaxUint32)
	if a.count-1 < math.MaxUint32 {
		suppressed = uint32(a.count - 1)
	}
	return Record{
		Series: series,
		TimeNs: a.firstNs,
		EndNs:  a.lastNs,
		Value:  a.last,
		Count:  a.count,
		Sum:    a.sum,
		Min:    a.min,
		Max:    a.max,
		Verdict: Verdict{
			Confidence:       Confidence(fl),
			Action:           act,
			Flags:            fl,
			Suppressed:       suppressed,
			LagMs:            lagMs(a.maxLagNs),
			FormatVersion:    FormatVersion,
			Rung:             rung,
			ThresholdVersion: thresholdVersion,
		},
	}
}

// Observe judges one sample and emits zero or more records through emit.
func (f *Filter) Observe(s Sample, emit func(Record)) {
	idx, ok := f.findOrInsert(s.Series)
	if !ok {
		f.UncheckedSeries = satAdd(f.UncheckedSeries, 1)
		a := newAgg(s.Value, s.ArrivalNs, 0, FlagUnchecked, 0, 0)
		emit(makeRecord(f.cfg.ThresholdVersion, s.Series, a, ActionPass, 0))
		return
	}
	window := f.cfg.WindowNs
	budget := f.cfg.Budget
	arrival := s.ArrivalNs

	// Global window roll and count.
	if !f.globalStarted {
		f.globalStarted = true
		f.globalStart = arrival
	} else if arrival >= satAddI(f.globalStart, window) {
		k := (arrival - f.globalStart) / window
		f.globalStart += k * window
		f.globalCount = 0
	}
	f.globalCount = satAdd(f.globalCount, 1)
	globalExceeded := f.globalCount > f.cfg.GlobalBudget

	spec := f.slots[idx].spec
	gapMult := f.cfg.GapMult
	sampleKeep := f.cfg.SampleKeep

	// Series window roll.
	st := &f.slots[idx].st
	if !st.windowInit {
		st.windowInit = true
		st.windowStart = arrival
	}
	if arrival >= satAddI(f.slots[idx].st.windowStart, window) {
		f.roll(idx, arrival, emit)
	}

	// Checks (SPEC section 8).
	checkFlags, lag := check(&spec, &f.slots[idx].st, s, gapMult)
	fl := checkFlags
	// Cold-path hazards (SPEC section 13).
	if spec.Cold {
		if f.ColdValidAt(arrival) {
			fl |= f.slots[idx].coldFlags
		} else {
			fl |= FlagUnchecked
		}
	}

	st = &f.slots[idx].st
	st.windowCount = satAdd(st.windowCount, 1)
	target := rungTarget(st.windowCount, budget)
	if target > st.rung {
		st.rung = target
	}
	if st.rung > 0 || globalExceeded {
		fl |= FlagTooRapid
	}
	rung := st.rung
	tv := f.cfg.ThresholdVersion

	switch rung {
	case 0:
		a := newAgg(s.Value, arrival, lag, fl, 0, 0)
		emit(makeRecord(tv, s.Series, a, ActionPass, 0))
	case 1, 2:
		mode := rung
		needsFlush := st.hasRun &&
			(st.run.mode != mode || (mode == 1 && math.Float64bits(st.run.last) != math.Float64bits(s.Value)))
		if needsFlush {
			run := st.run
			st.hasRun = false
			emit(makeRecord(tv, s.Series, run, runAction(run.mode), run.rung))
		}
		st = &f.slots[idx].st
		if st.hasRun {
			st.run.add(s.Value, arrival, lag, fl)
		} else {
			st.run = newAgg(s.Value, arrival, lag, fl, rung, mode)
			st.hasRun = true
		}
	default:
		st.sampleCtr = satAdd(st.sampleCtr, 1)
		kept := (st.sampleCtr-1)%sampleKeep == 0
		if kept {
			a := newAgg(s.Value, arrival, lag, fl, 3, 3)
			if st.hasDrop {
				d := st.dropped
				a.count = satAdd(a.count, d.count)
				a.sum += d.sum
				if d.min < a.min {
					a.min = d.min
				}
				if d.max > a.max {
					a.max = d.max
				}
				if d.maxLagNs > a.maxLagNs {
					a.maxLagNs = d.maxLagNs
				}
				a.flags |= d.flags
				if d.firstNs < a.firstNs {
					a.firstNs = d.firstNs
				}
				st.hasDrop = false
			}
			emit(makeRecord(tv, s.Series, a, ActionSample, 3))
		} else if st.hasDrop {
			st.dropped.add(s.Value, arrival, lag, fl)
		} else {
			st.dropped = newAgg(s.Value, arrival, lag, fl, 3, 3)
			st.hasDrop = true
		}
	}
}

// Tick advances time without a sample: MISSING records and window rolls.
func (f *Filter) Tick(now int64, emit func(Record)) {
	gapMult := f.cfg.GapMult
	window := f.cfg.WindowNs
	for idx := range f.slots {
		if !f.slots[idx].used {
			continue
		}
		spec := f.slots[idx].spec
		st := f.slots[idx].st
		if spec.ExpectedIntervalNs > 0 && st.hasLast && !st.reportedMissing {
			deadline := satAddI(st.lastEventNs, satMulI(gapMult, spec.ExpectedIntervalNs))
			if now > deadline {
				value := 0.0
				if st.hasValue {
					value = st.lastValue
				}
				a := newAgg(value, deadline, 0, FlagMissing, st.rung, 0)
				f.slots[idx].st.reportedMissing = true
				emit(makeRecord(f.cfg.ThresholdVersion, f.slots[idx].key, a, ActionAnnotate, st.rung))
			}
		}
		st = f.slots[idx].st
		if st.windowInit && now >= satAddI(st.windowStart, window) {
			f.roll(idx, now, emit)
		}
	}
}

// Drain flushes all pending state at end of stream.
func (f *Filter) Drain(emit func(Record)) {
	for idx := range f.slots {
		if f.slots[idx].used {
			f.flushPending(idx, emit)
		}
	}
}

// PendingSamples counts samples accepted but not yet emitted.
func (f *Filter) PendingSamples() uint64 {
	var n uint64
	for i := range f.slots {
		if f.slots[i].used {
			if f.slots[i].st.hasRun {
				n += f.slots[i].st.run.count
			}
			if f.slots[i].st.hasDrop {
				n += f.slots[i].st.dropped.count
			}
		}
	}
	return n
}

func (f *Filter) flushPending(idx int, emit func(Record)) {
	key := f.slots[idx].key
	st := f.slots[idx].st
	tv := f.cfg.ThresholdVersion
	if st.hasRun {
		emit(makeRecord(tv, key, st.run, runAction(st.run.mode), st.run.rung))
	}
	if st.hasDrop {
		emit(makeRecord(tv, key, st.dropped, ActionSample, 3))
	}
	f.slots[idx].st.hasRun = false
	f.slots[idx].st.hasDrop = false
}

func (f *Filter) roll(idx int, now int64, emit func(Record)) {
	f.flushPending(idx, emit)
	window := f.cfg.WindowNs
	st := &f.slots[idx].st
	k := (now - st.windowStart) / window
	st.windowStart += k * window
	st.windowCount = 0
	if st.rung > 0 {
		st.rung--
	}
}

// check runs checks 1 to 4 and the state update of SPEC section 8.
func check(spec *SeriesSpec, st *state, s Sample, gapMult int64) (uint16, int64) {
	var fl uint16
	event := s.EventNs
	arrival := s.ArrivalNs
	var lag int64
	if arrival > event {
		lag = arrival - event
	}
	st.reportedMissing = false

	// 1. Time order and delay.
	if event > arrival {
		fl |= FlagCorrupted
	}
	if spec.MaxLagNs > 0 && lag > spec.MaxLagNs {
		fl |= FlagDelayed
	}

	// 2. Out of order.
	ooo := (s.HasSeq && st.hasSeq && s.Seq <= st.lastSeq) || (st.hasLast && event < st.lastEventNs)
	if ooo {
		fl |= FlagOutOfOrder
	}

	// 3. Infrequent (in-order samples only).
	if !ooo && st.hasLast && spec.ExpectedIntervalNs > 0 {
		gap := satSubI(event, st.lastEventNs)
		if gap > satMulI(gapMult, spec.ExpectedIntervalNs) {
			fl |= FlagTooInfrequent
		}
	}

	// 4. Value bounds and steps.
	v := s.Value
	if !isFinite(v) {
		fl |= FlagCorrupted
	} else {
		if v < spec.Min || v > spec.Max || (spec.NonNegative && v < 0) {
			fl |= FlagOverflow
		}
		if !ooo && st.hasValue {
			if spec.Kind == Counter && v < st.lastValue {
				fl |= FlagOverflow
			}
			if spec.MaxStep > 0 && math.Abs(v-st.lastValue) > spec.MaxStep {
				fl |= FlagCorrupted
			}
		}
	}

	// 6. State update.
	if !ooo && isFinite(v) {
		st.hasValue = true
		st.lastValue = v
	}
	if !st.hasLast || event > st.lastEventNs {
		st.lastEventNs = event
	}
	st.hasLast = true
	if s.HasSeq {
		if !st.hasSeq || s.Seq > st.lastSeq {
			st.lastSeq = s.Seq
		}
		st.hasSeq = true
	}
	return fl, lag
}

func isFinite(v float64) bool {
	return !math.IsNaN(v) && !math.IsInf(v, 0)
}

func satAdd(a, b uint64) uint64 {
	if a > math.MaxUint64-b {
		return math.MaxUint64
	}
	return a + b
}

func satMul(a, b uint64) uint64 {
	if a != 0 && b > math.MaxUint64/a {
		return math.MaxUint64
	}
	return a * b
}

func satAddI(a, b int64) int64 {
	if b > 0 && a > math.MaxInt64-b {
		return math.MaxInt64
	}
	if b < 0 && a < math.MinInt64-b {
		return math.MinInt64
	}
	return a + b
}

func satSubI(a, b int64) int64 {
	if b < 0 && a > math.MaxInt64+b {
		return math.MaxInt64
	}
	if b > 0 && a < math.MinInt64+b {
		return math.MinInt64
	}
	return a - b
}

func satMulI(a, b int64) int64 {
	if a != 0 && b != 0 {
		p := a * b
		if p/b != a {
			if (a > 0) == (b > 0) {
				return math.MaxInt64
			}
			return math.MinInt64
		}
		return p
	}
	return 0
}
