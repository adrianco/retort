// Package core is the native Go port of the Plausibility hot path (ADR 3).
//
// It mirrors plausibility-core (Rust) line for line, following SPEC.md. The two must
// produce identical records for every input in corpus/ (ADR 4). It has no dependencies
// outside the standard library and does not allocate per sample.
//
// Floating-point rule (ADR 5): values are only compared, bit-compared, or
// subtracted/added once where the spec says so. Do not write expressions that the
// compiler could fuse into a multiply-add.
package core

import "math"

// FormatVersion is written into every verdict (ADR 2).
const FormatVersion uint8 = 1

// NoSeq means "this sample carries no sequence number".
const NoSeq uint64 = math.MaxUint64

// Flag bits (SPEC.md section 3).
const (
	FlagMissing       uint16 = 1 << 0
	FlagZeroed        uint16 = 1 << 1
	FlagOverflowed    uint16 = 1 << 2
	FlagCorrupted     uint16 = 1 << 3
	FlagOutOfOrder    uint16 = 1 << 4
	FlagTooRapid      uint16 = 1 << 5
	FlagTooInfrequent uint16 = 1 << 6
	FlagDelayed       uint16 = 1 << 7
	FlagCoordination  uint16 = 1 << 8
	FlagDegradation   uint16 = 1 << 9
	FlagUnchecked     uint16 = 1 << 10
	FlagSummarised    uint16 = 1 << 11
	HazardMask        uint16 = 0x03FF
	forceMask         uint16 = HazardMask &^ FlagTooRapid
)

// Action codes (SPEC.md section 3).
const (
	ActionPass      uint8 = 0
	ActionDedup     uint8 = 1
	ActionSummarise uint8 = 2
	ActionSample    uint8 = 3
)

var penalty = [12]uint8{200, 200, 150, 150, 60, 60, 40, 40, 80, 60, 127, 0}

// ConfidenceFor returns 255 minus the saturating sum of the penalties for the set bits.
func ConfidenceFor(flags uint16) uint8 {
	c := uint8(255)
	for bit := 0; bit < 12; bit++ {
		if flags&(1<<bit) != 0 {
			if c > penalty[bit] {
				c -= penalty[bit]
			} else {
				c = 0
			}
		}
	}
	return c
}

// Kind of a signal.
type Kind uint8

const (
	Gauge   Kind = 0
	Counter Kind = 1
)

// Verdict is the 16-byte record of ADR 2, as fields.
type Verdict struct {
	Confidence       uint8
	Action           uint8
	Flags            uint16
	Suppressed       uint32
	LagMs            uint32
	FormatVersion    uint8
	Rung             uint8
	ThresholdVersion uint16
}

// Bytes returns the 16-byte little-endian encoding of the verdict.
func (v Verdict) Bytes() [16]byte {
	var b [16]byte
	b[0] = v.Confidence
	b[1] = v.Action
	b[2] = byte(v.Flags)
	b[3] = byte(v.Flags >> 8)
	putU32(b[4:8], v.Suppressed)
	putU32(b[8:12], v.LagMs)
	b[12] = v.FormatVersion
	b[13] = v.Rung
	b[14] = byte(v.ThresholdVersion)
	b[15] = byte(v.ThresholdVersion >> 8)
	return b
}

func putU32(b []byte, x uint32) {
	b[0] = byte(x)
	b[1] = byte(x >> 8)
	b[2] = byte(x >> 16)
	b[3] = byte(x >> 24)
}

// Sample is one input sample. Times are nanoseconds.
type Sample struct {
	Series    uint64
	Kind      Kind
	Value     float64
	EventNs   int64
	ArrivalNs int64
	Seq       uint64
}

// Record is one output record (see plausibility-core Record).
type Record struct {
	Series  uint64
	Verdict Verdict
	Count   uint64
	Sum     float64
	Min     float64
	Max     float64
	Last    float64
	FirstNs int64
	LastNs  int64
}

// Config holds the thresholds and window settings (SPEC.md section 2).
type Config struct {
	Version          uint16
	WindowNs         int64
	Budget           uint32
	GlobalBudget     uint32
	SampleKeep       uint32
	MaxSeries        int
	IntervalNs       int64
	InfrequentFactor int64
	MissingAfterNs   int64
	MaxLagNs         int64
	Min              float64
	Max              float64
	MaxStep          float64
	ColdRequired     bool
	ColdValidUntilNs int64
}

// DefaultConfig returns the version 1 defaults (SPEC.md section 2).
func DefaultConfig() Config {
	return Config{
		Version:          1,
		WindowNs:         1_000_000_000,
		Budget:           100,
		GlobalBudget:     10_000,
		SampleKeep:       10,
		MaxSeries:        100_000,
		IntervalNs:       1_000_000_000,
		InfrequentFactor: 2,
		MissingAfterNs:   5_000_000_000,
		MaxLagNs:         5_000_000_000,
		Min:              math.Inf(-1),
		Max:              math.Inf(1),
		MaxStep:          math.Inf(1),
	}
}

type pending struct {
	n       uint64
	sum     float64
	min     float64
	max     float64
	last    float64
	firstNs int64
	lastNs  int64
	lagMs   uint32
	flags   uint16
	action  uint8
	window  int64
}

// add folds o, the newer aggregate, into p.
func (p *pending) add(o *pending) {
	if p.n == 0 {
		*p = *o
		return
	}
	p.n += o.n
	p.sum += o.sum
	if o.min < p.min {
		p.min = o.min
	}
	if o.max > p.max {
		p.max = o.max
	}
	p.last = o.last
	p.lastNs = o.lastNs
	p.lagMs = o.lagMs
	p.flags |= o.flags
	p.window = o.window
}

func pendingSingle(v float64, arrival int64, flags uint16, lagMs uint32, window int64) pending {
	return pending{
		n: 1, sum: v, min: v, max: v, last: v,
		firstNs: arrival, lastNs: arrival,
		lagMs: lagMs, flags: flags, action: ActionPass, window: window,
	}
}

type seriesState struct {
	occupied        bool
	key             uint64
	hasLast         bool
	lastEvent       int64
	lastArrival     int64
	lastSeq         uint64
	hasRaw          bool
	lastRaw         float64
	hasFinite       bool
	lastFinite      float64
	window          int64
	winCount        uint64
	rung            uint8
	sampleCtr       uint32
	missingReported bool
	pending         pending
}

func freshSeries(key uint64) seriesState {
	return seriesState{occupied: true, key: key, lastSeq: NoSeq, window: math.MinInt64}
}

// Filter is the hot-path state machine. It is not safe for concurrent use.
type Filter struct {
	cfg              Config
	slots            []seriesState
	mask             uint64
	length           int
	uncheckedSamples uint64
	globalWindow     int64
	globalCount      uint64
	lastIncludes     bool
}

// New builds a filter. window_ns and sample_keep are clamped to at least 1 (SPEC.md section 9).
func New(cfg Config) *Filter {
	if cfg.WindowNs < 1 {
		cfg.WindowNs = 1
	}
	if cfg.SampleKeep < 1 {
		cfg.SampleKeep = 1
	}
	want := 2 * cfg.MaxSeries
	if want < 2 {
		want = 2
	}
	cap := 1
	for cap < want {
		cap <<= 1
	}
	return &Filter{
		cfg:          cfg,
		slots:        make([]seriesState, cap),
		mask:         uint64(cap - 1),
		globalWindow: math.MinInt64,
	}
}

// Config returns the filter's (clamped) configuration.
func (f *Filter) Config() Config { return f.cfg }

// SeriesCount is the number of series tracked.
func (f *Filter) SeriesCount() int { return f.length }

// UncheckedSamples is the number of samples passed through unchecked because the table was full.
func (f *Filter) UncheckedSamples() uint64 { return f.uncheckedSamples }

// mix is the splitmix64 finaliser (SPEC.md section 10).
func mix(x uint64) uint64 {
	x ^= x >> 30
	x *= 0xbf58476d1ce4e5b9
	x ^= x >> 27
	x *= 0x94d049bb133111eb
	x ^= x >> 31
	return x
}

func (f *Filter) findOrInsert(key uint64) int {
	i := mix(key) & f.mask
	for {
		s := &f.slots[i]
		if !s.occupied {
			if f.length >= f.cfg.MaxSeries {
				return -1
			}
			f.slots[i] = freshSeries(key)
			f.length++
			return int(i)
		}
		if s.key == key {
			return int(i)
		}
		i = (i + 1) & f.mask
	}
}

// floorDiv is floor division for b > 0, matching Rust's div_euclid for positive divisors.
func floorDiv(a, b int64) int64 {
	q := a / b
	if a%b < 0 {
		q--
	}
	return q
}

func satSub(a, b int64) int64 {
	r := a - b
	if (a >= 0) != (b >= 0) && (r >= 0) != (a >= 0) {
		if a >= 0 {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return r
}

func satAdd(a, b int64) int64 {
	r := a + b
	if (a >= 0) == (b >= 0) && (r >= 0) != (a >= 0) {
		if a >= 0 {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return r
}

func satMul(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	r := a * b
	if r/b != a || (a == -1 && b == math.MinInt64) || (b == -1 && a == math.MinInt64) {
		if (a < 0) != (b < 0) {
			return math.MinInt64
		}
		return math.MaxInt64
	}
	return r
}

func lagMsOf(arrival, event int64) (int64, uint32) {
	lagNs := satSub(arrival, event)
	if lagNs < 0 {
		lagNs = 0
	}
	ms := lagNs / 1_000_000
	if ms > math.MaxUint32 {
		ms = math.MaxUint32
	}
	return lagNs, uint32(ms)
}

func actionForRung(rung uint8) uint8 {
	switch rung {
	case 0:
		return ActionPass
	case 1:
		return ActionDedup
	case 2:
		return ActionSummarise
	default:
		return ActionSample
	}
}

func recordFrom(series uint64, agg *pending, act uint8, rung uint8, version uint16) Record {
	n := agg.n
	flags := agg.flags
	if n > 1 {
		flags |= FlagSummarised
	}
	var suppressed uint32
	if n > 1 {
		s := n - 1
		if s > math.MaxUint32 {
			s = math.MaxUint32
		}
		suppressed = uint32(s)
	}
	return Record{
		Series: series,
		Verdict: Verdict{
			Confidence:       ConfidenceFor(flags),
			Action:           act,
			Flags:            flags,
			Suppressed:       suppressed,
			LagMs:            agg.lagMs,
			FormatVersion:    FormatVersion,
			Rung:             rung,
			ThresholdVersion: version,
		},
		Count:   n,
		Sum:     agg.sum,
		Min:     agg.min,
		Max:     agg.max,
		Last:    agg.last,
		FirstNs: agg.firstNs,
		LastNs:  agg.lastNs,
	}
}

func (f *Filter) passthrough(s *Sample) Record {
	_, lagMs := lagMsOf(s.ArrivalNs, s.EventNs)
	p := pendingSingle(s.Value, s.ArrivalNs, FlagUnchecked, lagMs, 0)
	return recordFrom(s.Series, &p, ActionPass, 0, f.cfg.Version)
}

// IncludesCurrent reports whether the record returned by the last Observe call includes
// the sample that was passed in. It is false for a summary that closed at a window roll;
// in that case the sample itself was absorbed into the pending aggregate.
func (f *Filter) IncludesCurrent() bool { return f.lastIncludes }

// Observe judges one sample. It returns at most one record; ok is false when the sample
// was absorbed by the ladder and will be reported by a later record.
func (f *Filter) Observe(s Sample) (rec Record, ok bool) {
	c := f.cfg
	idx := f.findOrInsert(s.Series)
	if idx < 0 {
		f.uncheckedSamples++
		f.lastIncludes = true
		return f.passthrough(&s), true
	}

	event := s.EventNs
	arrival := s.ArrivalNs
	lagNs, lagMs := lagMsOf(arrival, event)
	w := floorDiv(arrival, c.WindowNs)
	var flags uint16

	// Global budget (ADR 6).
	if f.globalWindow != w {
		f.globalWindow = w
		f.globalCount = 0
	}
	f.globalCount++
	if f.globalCount > uint64(c.GlobalBudget) {
		flags |= FlagTooRapid
	}

	st := &f.slots[idx]

	// Hazards 1 and 7.
	if st.hasLast {
		gap := satSub(arrival, st.lastArrival)
		if gap > c.MissingAfterNs && !st.missingReported {
			flags |= FlagMissing
		}
		egap := satSub(event, st.lastEvent)
		if egap > satMul(c.IntervalNs, c.InfrequentFactor) {
			flags |= FlagTooInfrequent
		}
	}
	st.missingReported = false

	// Hazard 5.
	if s.Seq != NoSeq {
		if st.lastSeq != NoSeq && s.Seq <= st.lastSeq {
			flags |= FlagOutOfOrder
		}
		if st.lastSeq == NoSeq || s.Seq > st.lastSeq {
			st.lastSeq = s.Seq
		}
	} else if st.hasLast && event < st.lastEvent {
		flags |= FlagOutOfOrder
	}
	if !st.hasLast || event > st.lastEvent {
		st.lastEvent = event
	}
	st.hasLast = true
	st.lastArrival = arrival

	// Hazard 8.
	if lagNs > c.MaxLagNs {
		flags |= FlagDelayed
	}

	// Hazards 3 and 4.
	v := s.Value
	if isFinite(v) {
		if v < c.Min || v > c.Max {
			flags |= FlagOverflowed
		}
		if s.Kind == Counter && st.hasFinite && v < st.lastFinite {
			flags |= FlagOverflowed
		}
		if st.hasFinite && math.Abs(v-st.lastFinite) > c.MaxStep {
			flags |= FlagCorrupted
		}
		st.lastFinite = v
		st.hasFinite = true
	} else {
		flags |= FlagCorrupted
	}

	// Cold expiry.
	if c.ColdRequired && event > c.ColdValidUntilNs {
		flags |= FlagUnchecked
	}

	dup := st.hasRaw && math.Float64bits(v) == math.Float64bits(st.lastRaw)
	st.lastRaw = v
	st.hasRaw = true

	// Spike ladder (ADR 6).
	var closed Record
	hasClosed := false
	if st.window != w {
		st.window = w
		st.winCount = 0
		if st.rung > 0 {
			st.rung--
		}
		if st.pending.n > 0 && st.pending.action == ActionSummarise {
			closed = recordFrom(s.Series, &st.pending, st.pending.action, st.rung, c.Version)
			hasClosed = true
			st.pending = pending{}
		}
	}
	st.winCount++
	b := uint64(c.Budget)
	var target uint8
	switch {
	case st.winCount <= b:
		target = 0
	case st.winCount <= b*4:
		target = 1
	case st.winCount <= b*16:
		target = 2
	default:
		target = 3
	}
	if st.winCount > b {
		flags |= FlagTooRapid
	}
	if target > st.rung {
		st.rung = target
	}
	rung := st.rung

	st.sampleCtr++ // wraps like Rust's wrapping_add
	forced := flags&forceMask != 0
	var emitNow bool
	switch rung {
	case 0:
		emitNow = true
	case 1:
		emitNow = !(dup && !forced)
	case 2:
		emitNow = false
	default:
		keep := (st.sampleCtr-1)%c.SampleKeep == 0
		emitNow = keep || forced
	}

	act := actionForRung(rung)
	cur := pendingSingle(v, arrival, flags, lagMs, w)
	cur.action = act

	if hasClosed || !emitNow {
		// One record per call: the sample joins the pending aggregate.
		st.pending.add(&cur)
		st.pending.action = act
		st.pending.window = w
		if hasClosed {
			f.lastIncludes = false
			return closed, true
		}
		f.lastIncludes = false
		return Record{}, false
	}
	agg := st.pending
	agg.add(&cur)
	st.pending = pending{}
	f.lastIncludes = true
	return recordFrom(s.Series, &agg, act, rung, c.Version), true
}

// Tick advances stream time. It appends a MISSING record for each series whose staleness
// deadline has passed (once per gap), and flushes aggregates whose window has ended.
// Records are appended in table slot order.
func (f *Filter) Tick(nowNs int64, out []Record) []Record {
	c := f.cfg
	curW := floorDiv(nowNs, c.WindowNs)
	for i := range f.slots {
		st := &f.slots[i]
		if !st.occupied {
			continue
		}
		if st.hasLast && !st.missingReported {
			deadline := satAdd(st.lastArrival, c.MissingAfterNs)
			if nowNs > deadline {
				st.missingReported = true
				out = append(out, Record{
					Series: st.key,
					Verdict: Verdict{
						Confidence:       ConfidenceFor(FlagMissing),
						Action:           ActionPass,
						Flags:            FlagMissing,
						Suppressed:       0,
						LagMs:            0,
						FormatVersion:    FormatVersion,
						Rung:             st.rung,
						ThresholdVersion: c.Version,
					},
					Count:   0,
					Sum:     0,
					Min:     0,
					Max:     0,
					Last:    st.lastRaw,
					FirstNs: deadline,
					LastNs:  deadline,
				})
			}
		}
		if st.pending.n > 0 && st.pending.window < curW {
			out = append(out, recordFrom(st.key, &st.pending, st.pending.action, st.rung, c.Version))
			st.pending = pending{}
		}
	}
	return out
}

func isFinite(v float64) bool {
	return !math.IsNaN(v) && !math.IsInf(v, 0)
}
