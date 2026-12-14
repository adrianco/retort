// Package core is the native Go port of the plausibility hot path
// (ADR 3). It must produce records identical to the Rust reference
// `plausibility-core` for every input (ADR 4); see SPEC.md.
//
// Integer arithmetic only, except the max_step subtraction and the summary
// sum (ADR 5). No allocation per sample after construction.
package core

import (
	"math"
	"sort"
)

const (
	FormatVersion = 1
	SketchCap     = 16
	OverflowLimit = 9223372036854775808.0
)

// Flag bits (SPEC.md §3).
const (
	Missing      uint16 = 1 << 0
	Zeroed       uint16 = 1 << 1
	Overflowed   uint16 = 1 << 2
	Corrupted    uint16 = 1 << 3
	OutOfOrder   uint16 = 1 << 4
	TooRapid     uint16 = 1 << 5
	Infrequent   uint16 = 1 << 6
	Delayed      uint16 = 1 << 7
	Coordination uint16 = 1 << 8
	Degradation  uint16 = 1 << 9
	Unchecked    uint16 = 1 << 10
	Summarised   uint16 = 1 << 11

	HazardMask   uint16 = 0x03ff
	ColdMask            = Zeroed | Corrupted | Coordination | Degradation
	ReservedMask uint16 = 0xf000
)

var Penalties = [12]uint8{255, 128, 160, 192, 96, 32, 64, 64, 64, 48, 32, 0}

type Action uint8

const (
	ActionPass Action = iota
	ActionAnnotate
	ActionDedup
	ActionSummarise
	ActionSample
)

var actionNames = [...]string{"pass", "annotate", "dedup", "summarise", "sample"}

func (a Action) String() string { return actionNames[a] }

type Rung uint8

const (
	RungPass Rung = iota
	RungDedup
	RungSummarise
	RungSample
)

var rungNames = [...]string{"pass", "dedup", "summarise", "sample"}

func (r Rung) String() string { return rungNames[r] }

type SeriesKind uint8

const (
	Gauge SeriesKind = iota
	Counter
)

type SeriesConfig struct {
	ExpectedIntervalNs int64
	Kind               SeriesKind
	Min, Max, MaxStep  float64
	LagLimitNs         int64
	Budget             uint32
	ColdFlags          uint16
}

func DefaultSeriesConfig() SeriesConfig {
	return SeriesConfig{
		Min: math.Inf(-1), Max: math.Inf(1), MaxStep: math.Inf(1), Budget: 100,
	}
}

type SeriesOverride struct {
	ID  uint64
	Cfg SeriesConfig
}

type Table struct {
	Version          uint16
	WindowNs         int64
	GlobalBudget     uint64
	SampleKeep       uint32
	StaleMult        int64
	InfrequentMult   int64
	ColdEnabled      bool
	ColdValidUntilNs int64
	Default          SeriesConfig
	Series           []SeriesOverride
}

func DefaultTable() Table {
	return Table{
		Version: 1, WindowNs: 1_000_000_000, GlobalBudget: math.MaxUint64, SampleKeep: 4,
		StaleMult: 3, InfrequentMult: 2, Default: DefaultSeriesConfig(),
	}
}

// Normalise sorts overrides by id (later duplicates win) and clamps invalid values.
func (t Table) Normalise() Table {
	s := append([]SeriesOverride(nil), t.Series...)
	sort.SliceStable(s, func(i, j int) bool { return s[i].ID < s[j].ID })
	out := s[:0]
	for _, e := range s {
		if len(out) > 0 && out[len(out)-1].ID == e.ID {
			out[len(out)-1] = e
		} else {
			out = append(out, e)
		}
	}
	t.Series = out
	if t.WindowNs <= 0 {
		t.WindowNs = 1_000_000_000
	}
	if t.SampleKeep == 0 {
		t.SampleKeep = 1
	}
	if t.StaleMult <= 0 {
		t.StaleMult = 3
	}
	if t.InfrequentMult <= 0 {
		t.InfrequentMult = 2
	}
	return t
}

func (t *Table) Lookup(id uint64) SeriesConfig {
	i := sort.Search(len(t.Series), func(i int) bool { return t.Series[i].ID >= id })
	if i < len(t.Series) && t.Series[i].ID == id {
		return t.Series[i].Cfg
	}
	return t.Default
}

type Sample struct {
	Series    uint64
	EventNs   int64
	ArrivalNs int64
	HasSeq    bool
	Seq       uint64
	Value     float64
}

type RecordKind uint8

const (
	KindSample RecordKind = iota
	KindRun
	KindSummary
	KindMissing
)

var kindNames = [...]string{"sample", "run", "summary", "missing"}

func (k RecordKind) String() string { return kindNames[k] }

type Bucket struct {
	Index int32
	Count uint32
}

type Sketch struct {
	Len     uint8
	Buckets [SketchCap]Bucket
}

// SketchIndex returns the bucket index of v; ok is false for NaN and infinities.
func SketchIndex(v float64) (int32, bool) {
	if math.IsNaN(v) || math.IsInf(v, 0) {
		return 0, false
	}
	bits := math.Float64bits(v)
	exp := int32((bits >> 52) & 0x7ff)
	if exp == 0 {
		return 0, true
	}
	mant := int32((bits >> 48) & 0xf)
	idx := (exp << 4) | mant
	if bits>>63 == 1 {
		return -idx, true
	}
	return idx, true
}

func satAddU32(a, b uint32) uint32 {
	if a > math.MaxUint32-b {
		return math.MaxUint32
	}
	return a + b
}

func (s *Sketch) Slice() []Bucket { return s.Buckets[:s.Len] }

func (s *Sketch) Add(v float64) {
	idx, ok := SketchIndex(v)
	if !ok {
		return
	}
	n := int(s.Len)
	pos := n
	for i := 0; i < n; i++ {
		if s.Buckets[i].Index == idx {
			s.Buckets[i].Count = satAddU32(s.Buckets[i].Count, 1)
			return
		}
		if s.Buckets[i].Index > idx {
			pos = i
			break
		}
	}
	if n == SketchCap {
		if pos == 0 {
			s.Buckets[0].Count = satAddU32(s.Buckets[0].Count, 1)
			return
		}
		s.Buckets[1].Count = satAddU32(s.Buckets[1].Count, s.Buckets[0].Count)
		for i := 0; i < n-1; i++ {
			s.Buckets[i] = s.Buckets[i+1]
		}
		s.Len--
		pos--
	}
	n = int(s.Len)
	for i := n; i > pos; i-- {
		s.Buckets[i] = s.Buckets[i-1]
	}
	s.Buckets[pos] = Bucket{idx, 1}
	s.Len++
}

type Verdict struct {
	Confidence       uint8
	Action           Action
	Flags            uint16
	Suppressed       uint32
	LagMs            uint32
	FormatVersion    uint8
	Rung             Rung
	ThresholdVersion uint16
}

// Bytes encodes the 16-byte little-endian verdict (ADR 2).
func (v Verdict) Bytes() [16]byte {
	var b [16]byte
	b[0] = v.Confidence
	b[1] = uint8(v.Action)
	b[2], b[3] = byte(v.Flags), byte(v.Flags>>8)
	for i := 0; i < 4; i++ {
		b[4+i] = byte(v.Suppressed >> (8 * i))
		b[8+i] = byte(v.LagMs >> (8 * i))
	}
	b[12] = v.FormatVersion
	b[13] = uint8(v.Rung)
	b[14], b[15] = byte(v.ThresholdVersion), byte(v.ThresholdVersion>>8)
	return b
}

type Record struct {
	Kind           RecordKind
	Series         uint64
	FirstNs        int64
	LastNs         int64
	Count          uint32
	Sum            float64
	Min, Max, Last float64
	Verdict        Verdict
	Sketch         Sketch
}

func Confidence(flags uint16) uint8 {
	c := 255
	for bit, pen := range Penalties {
		if flags&(1<<bit) != 0 {
			c -= int(pen)
			if c < 0 {
				c = 0
			}
		}
	}
	return uint8(c)
}

type aggKind uint8

const (
	aggNone aggKind = iota
	aggRun
	aggSummary
	aggSampled
)

type agg struct {
	kind            aggKind
	window          int64
	firstNs, lastNs int64
	count           uint32
	sum, min, max   float64
	last            float64
	flags           uint16
	lagMs           uint32
	sketch          Sketch
}

type seriesState struct {
	occupied        bool
	id              uint64
	cfg             SeriesConfig
	cfgVersion      uint16
	hasPrev         bool
	lastEventNs     int64
	lastArrivalNs   int64
	hasSeq          bool
	lastSeq         uint64
	hasValue        bool
	lastValue       float64
	missingReported bool
	window          int64
	windowCount     uint32
	rung            uint8
	agg             agg
}

type Stats struct {
	SamplesIn, RecordsOut, ActiveSeries, OverflowSeries, Suppressed uint64
}

// Sink receives each output record. The pointer is only valid during the call.
type Sink func(*Record)

type Filter struct {
	table         *Table
	slots         []seriesState
	shift         uint
	maxSeries     int
	globalWindow  int64
	globalCount   uint64
	globalStarted bool
	stats         Stats
	scratch       Record
}

func remEuclid(t, w int64) int64 {
	r := t % w
	if r < 0 {
		r += w
	}
	return r
}

func windowOf(t, w int64) int64 { return t - remEuclid(t, w) }

func satSubI64(a, b int64) int64 {
	d := a - b
	if (b < 0 && d < a) || (b > 0 && d > a) {
		if b < 0 {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return d
}

func satAddI64(a, b int64) int64 {
	s := a + b
	if (b > 0 && s < a) || (b < 0 && s > a) {
		if b > 0 {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return s
}

func satMulI64(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	p := a * b
	if p/b != a || (a == -1 && b == math.MinInt64) || (b == -1 && a == math.MinInt64) {
		if (a > 0) == (b > 0) {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return p
}

func lagMs(lagNs int64) uint32 {
	if lagNs <= 0 {
		return 0
	}
	ms := lagNs / 1_000_000
	if ms > math.MaxUint32 {
		return math.MaxUint32
	}
	return uint32(ms)
}

func targetRung(count, budget uint32) uint8 {
	c, b := uint64(count), uint64(budget)
	switch {
	case c <= b:
		return 0
	case c <= 4*b:
		return 1
	case c <= 16*b:
		return 2
	}
	return 3
}

func nextPow2(n int) int {
	p := 1
	for p < n {
		p <<= 1
	}
	return p
}

// New builds a filter with a fixed-capacity series table.
func New(maxSeries int, table Table) *Filter {
	if maxSeries < 1 {
		maxSeries = 1
	}
	capacity := nextPow2(2 * maxSeries)
	if capacity < 2 {
		capacity = 2
	}
	tz := uint(0)
	for (1 << tz) < capacity {
		tz++
	}
	t := table.Normalise()
	return &Filter{table: &t, slots: make([]seriesState, capacity), shift: 64 - tz, maxSeries: maxSeries}
}

// SetTable swaps in a new threshold table (already normalised).
func (f *Filter) SetTable(t *Table) { f.table = t }
func (f *Filter) Table() *Table     { return f.table }
func (f *Filter) Stats() Stats      { return f.stats }

func (f *Filter) findSlot(id uint64) int {
	mask := len(f.slots) - 1
	i := int((id * 0x9E3779B97F4A7C15) >> f.shift)
	for {
		s := &f.slots[i]
		if !s.occupied {
			if int(f.stats.ActiveSeries) >= f.maxSeries {
				return -1
			}
			*s = seriesState{occupied: true, id: id, cfg: f.table.Lookup(id), cfgVersion: f.table.Version}
			f.stats.ActiveSeries++
			return i
		}
		if s.id == id {
			return i
		}
		i = (i + 1) & mask
	}
}

func (f *Filter) emit(sink Sink, r *Record) {
	f.stats.RecordsOut++
	if r.Kind != KindMissing {
		f.stats.Suppressed += uint64(r.Verdict.Suppressed)
	}
	sink(r)
}

func (f *Filter) flushAgg(s *seriesState, version uint16, sink Sink) {
	a := &s.agg
	var kind RecordKind
	var action Action
	var rung Rung
	switch a.kind {
	case aggNone:
		return
	case aggRun:
		kind, action, rung = KindRun, ActionDedup, RungDedup
	case aggSummary:
		kind, action, rung = KindSummary, ActionSummarise, RungSummarise
	default:
		kind, action, rung = KindSample, ActionSample, RungSample
	}
	flags := a.flags | Summarised
	r := &f.scratch
	*r = Record{
		Kind: kind, Series: s.id, FirstNs: a.firstNs, LastNs: a.lastNs, Count: a.count,
		Sum: a.sum, Min: a.min, Max: a.max, Last: a.last,
		Verdict: Verdict{
			Confidence: Confidence(flags), Action: action, Flags: flags,
			Suppressed: a.count - min32(a.count, 1), LagMs: a.lagMs,
			FormatVersion: FormatVersion, Rung: rung, ThresholdVersion: version,
		},
	}
	if kind == KindSummary {
		r.Sketch = a.sketch
	}
	s.agg = agg{}
	f.emit(sink, r)
}

func min32(a, b uint32) uint32 {
	if a < b {
		return a
	}
	return b
}

// Observe judges one sample, emitting zero, one or two records.
func (f *Filter) Observe(x *Sample, sink Sink) {
	f.stats.SamplesIn++
	t := f.table
	v := x.Value

	gw := windowOf(x.ArrivalNs, t.WindowNs)
	if !f.globalStarted || gw > f.globalWindow {
		f.globalStarted = true
		f.globalWindow = gw
		f.globalCount = 0
	}
	if f.globalCount != math.MaxUint64 {
		f.globalCount++
	}
	globalRapid := f.globalCount > t.GlobalBudget

	idx := f.findSlot(x.Series)
	if idx < 0 {
		f.stats.OverflowSeries++
		flags := Unchecked
		r := &f.scratch
		*r = Record{
			Kind: KindSample, Series: x.Series, FirstNs: x.ArrivalNs, LastNs: x.ArrivalNs, Count: 1,
			Sum: v, Min: v, Max: v, Last: v,
			Verdict: Verdict{
				Confidence: Confidence(flags), Action: ActionAnnotate, Flags: flags,
				LagMs: lagMs(satSubI64(x.ArrivalNs, x.EventNs)), FormatVersion: FormatVersion,
				Rung: RungPass, ThresholdVersion: t.Version,
			},
		}
		f.emit(sink, r)
		return
	}
	s := &f.slots[idx]
	if s.cfgVersion != t.Version {
		s.cfg = t.Lookup(s.id)
		s.cfgVersion = t.Version
	}
	cfg := s.cfg
	var flags uint16

	lag := satSubI64(x.ArrivalNs, x.EventNs)
	lms := lagMs(lag)
	if cfg.LagLimitNs > 0 && lag > cfg.LagLimitNs {
		flags |= Delayed
	}

	if s.hasPrev {
		seqBack := x.HasSeq && s.hasSeq && x.Seq <= s.lastSeq
		if seqBack || x.EventNs < s.lastEventNs {
			flags |= OutOfOrder
		} else if cfg.ExpectedIntervalNs > 0 {
			gap := satSubI64(x.EventNs, s.lastEventNs)
			if gap > satMulI64(t.InfrequentMult, cfg.ExpectedIntervalNs) {
				flags |= Infrequent
			}
		}
	}

	overflow := math.IsInf(v, 0) || v >= OverflowLimit || v <= -OverflowLimit
	if cfg.Kind == Counter {
		if v < 0.0 {
			overflow = true
		}
		if s.hasValue && v < s.lastValue {
			overflow = true
		}
	}
	if overflow {
		flags |= Overflowed
	}
	corrupt := math.IsNaN(v)
	if !overflow && (v < cfg.Min || v > cfg.Max) {
		corrupt = true
	}
	if s.hasValue && isFinite(v) && isFinite(s.lastValue) {
		d := float64(v - s.lastValue)
		if d > cfg.MaxStep || -d > cfg.MaxStep {
			corrupt = true
		}
	}
	if corrupt {
		flags |= Corrupted
	}

	w := windowOf(x.ArrivalNs, t.WindowNs)
	if s.windowCount == 0 && !s.hasPrev {
		s.window = w
	} else if w > s.window {
		k := (w - s.window) / t.WindowNs
		if k > 3 {
			k = 3
		}
		if int64(s.rung) > k {
			s.rung -= uint8(k)
		} else {
			s.rung = 0
		}
		s.window = w
		s.windowCount = 0
	}
	if s.agg.kind != aggNone && s.agg.window != s.window {
		f.flushAgg(s, t.Version, sink)
	}
	s.windowCount = satAddU32(s.windowCount, 1)
	if s.windowCount > cfg.Budget || globalRapid {
		flags |= TooRapid
	}

	if t.ColdEnabled {
		if x.ArrivalNs <= t.ColdValidUntilNs {
			flags |= cfg.ColdFlags & ColdMask
		} else {
			flags |= Unchecked
		}
	}

	if !s.hasPrev || x.EventNs > s.lastEventNs {
		s.lastEventNs = x.EventNs
	}
	if !s.hasPrev || x.ArrivalNs > s.lastArrivalNs {
		s.lastArrivalNs = x.ArrivalNs
	}
	if x.HasSeq && (!s.hasSeq || x.Seq > s.lastSeq) {
		s.lastSeq = x.Seq
		s.hasSeq = true
	}
	if !math.IsNaN(v) {
		s.lastValue = v
		s.hasValue = true
	}
	s.hasPrev = true
	s.missingReported = false

	if tr := targetRung(s.windowCount, cfg.Budget); tr > s.rung {
		s.rung = tr
	}
	var want aggKind
	switch s.rung {
	case 0:
		want = aggNone
	case 1:
		want = aggRun
	case 2:
		want = aggSummary
	default:
		want = aggSampled
	}
	if s.agg.kind != aggNone && s.agg.kind != want {
		f.flushAgg(s, t.Version, sink)
	}
	if want == aggNone {
		action := ActionPass
		if flags != 0 {
			action = ActionAnnotate
		}
		r := &f.scratch
		*r = Record{
			Kind: KindSample, Series: s.id, FirstNs: x.ArrivalNs, LastNs: x.ArrivalNs, Count: 1,
			Sum: v, Min: v, Max: v, Last: v,
			Verdict: Verdict{
				Confidence: Confidence(flags), Action: action, Flags: flags, LagMs: lms,
				FormatVersion: FormatVersion, Rung: RungPass, ThresholdVersion: t.Version,
			},
		}
		f.emit(sink, r)
		return
	}
	if want == aggRun && s.agg.kind == aggRun && math.Float64bits(s.agg.last) != math.Float64bits(v) {
		f.flushAgg(s, t.Version, sink)
	}
	a := &s.agg
	if a.kind == aggNone {
		*a = agg{kind: want, window: s.window, firstNs: x.ArrivalNs, min: v, max: v}
	} else {
		if v < a.min {
			a.min = v
		}
		if v > a.max {
			a.max = v
		}
	}
	a.lastNs = x.ArrivalNs
	a.count = satAddU32(a.count, 1)
	a.sum = float64(a.sum + v)
	a.last = v
	a.flags |= flags
	if lms > a.lagMs {
		a.lagMs = lms
	}
	if want == aggSummary {
		a.sketch.Add(v)
	}
	if want == aggSampled && a.count >= t.SampleKeep {
		f.flushAgg(s, t.Version, sink)
	}
}

func isFinite(v float64) bool { return !math.IsNaN(v) && !math.IsInf(v, 0) }

// Tick advances stream time: closes finished windows and reports missing updates.
func (f *Filter) Tick(nowNs int64, sink Sink) {
	t := f.table
	for i := range f.slots {
		s := &f.slots[i]
		if !s.occupied {
			continue
		}
		if s.cfgVersion != t.Version {
			s.cfg = t.Lookup(s.id)
			s.cfgVersion = t.Version
		}
		if s.agg.kind != aggNone && nowNs >= satAddI64(s.agg.window, t.WindowNs) {
			f.flushAgg(s, t.Version, sink)
		}
		e := s.cfg.ExpectedIntervalNs
		if e > 0 && s.hasPrev && !s.missingReported {
			deadline := satAddI64(s.lastArrivalNs, satMulI64(t.StaleMult, e))
			if nowNs >= deadline {
				f.flushAgg(s, t.Version, sink)
				flags := Missing
				if t.ColdEnabled && deadline > t.ColdValidUntilNs {
					flags |= Unchecked
				}
				s.missingReported = true
				r := &f.scratch
				nan := math.NaN()
				*r = Record{
					Kind: KindMissing, Series: s.id, FirstNs: deadline, LastNs: deadline,
					Min: nan, Max: nan, Last: nan,
					Verdict: Verdict{
						Confidence: Confidence(flags), Action: ActionAnnotate, Flags: flags,
						FormatVersion: FormatVersion, Rung: rungOf(s.rung), ThresholdVersion: t.Version,
					},
				}
				f.emit(sink, r)
			}
		}
	}
}

func rungOf(r uint8) Rung {
	if r > 3 {
		return RungSample
	}
	return Rung(r)
}

// Flush emits every pending aggregate.
func (f *Filter) Flush(sink Sink) {
	for i := range f.slots {
		if f.slots[i].occupied {
			f.flushAgg(&f.slots[i], f.table.Version, sink)
		}
	}
}
