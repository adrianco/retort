package core

import (
	"math"
	"sort"
)

const noneHeapPos uint32 = math.MaxUint32

type Stats struct {
	Samples uint64
	Records uint64
	Missing uint64
	OverCap uint64
	Retired uint64
}

type acc struct {
	count        uint64
	firstSeq     uint64
	lastSeq      uint64
	firstEventNs int64
	lastEventNs  int64
	firstArrival int64
	lastArrival  int64
	lastValue    float64
	finite       uint64
	sum          float64
	min          float64
	max          float64
	sketch       Sketch
	trackSketch  bool
	flags        uint16
	lagMs        uint32
	version      uint16
}

func accStart(s Sample, flags uint16, lagMs uint32, version uint16, trackSketch bool) acc {
	a := acc{
		count: 1, firstSeq: s.Seq, lastSeq: s.Seq, firstEventNs: s.EventNs, lastEventNs: s.EventNs,
		firstArrival: s.ArrivalNs, lastArrival: s.ArrivalNs, lastValue: s.Value,
		sum: 0, min: math.NaN(), max: math.NaN(), sketch: NewSketch(), trackSketch: trackSketch,
		flags: flags, lagMs: lagMs, version: version,
	}
	a.absorb(s.Value)
	return a
}
func (a *acc) add(s Sample, flags uint16, lagMs uint32) {
	a.count = satAddU64(a.count, 1)
	a.lastSeq = s.Seq
	a.lastEventNs = s.EventNs
	a.lastArrival = s.ArrivalNs
	a.lastValue = s.Value
	a.flags |= flags
	if lagMs > a.lagMs {
		a.lagMs = lagMs
	}
	a.absorb(s.Value)
}
func (a *acc) absorb(v float64) {
	if math.IsNaN(v) || math.IsInf(v, 0) {
		return
	}
	if a.finite == 0 {
		a.min = v
		a.max = v
	} else {
		if v < a.min {
			a.min = v
		}
		if v > a.max {
			a.max = v
		}
	}
	a.finite++
	a.sum += v
	if a.trackSketch {
		a.sketch.Add(v, 1)
	}
}

type dropAcc struct {
	count        uint64
	firstSeq     uint64
	lastSeq      uint64
	firstEventNs int64
	lastEventNs  int64
	firstArrival int64
	lastArrival  int64
	flags        uint16
	lagMs        uint32
	version      uint16
}

func dropStart(s Sample, flags uint16, lagMs uint32, version uint16) dropAcc {
	return dropAcc{count: 1, firstSeq: s.Seq, lastSeq: s.Seq, firstEventNs: s.EventNs, lastEventNs: s.EventNs, firstArrival: s.ArrivalNs, lastArrival: s.ArrivalNs, flags: flags, lagMs: lagMs, version: version}
}
func (d *dropAcc) add(s Sample, flags uint16, lagMs uint32) {
	d.count = satAddU64(d.count, 1)
	d.lastSeq = s.Seq
	d.lastEventNs = s.EventNs
	d.lastArrival = s.ArrivalNs
	d.flags |= flags
	if lagMs > d.lagMs {
		d.lagMs = lagMs
	}
}

type slot struct {
	series       uint64
	seen         uint32
	lastArrival  int64
	lastEvent    int64
	lastSeq      uint64
	prev         float64
	prevValid    bool
	expected     int64
	lagBase      int64
	infreqStreak uint32
	deadline     int64
	heapPos      uint32
	window       int64
	winCount     uint32
	rung         uint8
	pend         *acc
	pendSummary  bool
	drop         *dropAcc
	keepSeen     uint64
}

func lagMsOf(lagNs int64) uint32 {
	if lagNs <= 0 {
		return 0
	}
	v := lagNs / 1000000
	if v > int64(math.MaxUint32) {
		return math.MaxUint32
	}
	return uint32(v)
}

func rungFor(count, budget uint32) uint8 {
	c := uint64(count)
	b := uint64(budget)
	if c <= b {
		return 0
	}
	if c <= 4*b {
		return 1
	}
	if c <= 16*b {
		return 2
	}
	return 3
}

func verdictFor(flagBits uint16, act uint8, rung uint8, suppressed uint32, lagMs uint32, version uint16) Verdict {
	if suppressed > 0 {
		flagBits |= SUMMARISED
	}
	return Verdict{Confidence: ConfidenceFor(flagBits), Action: act, Flags: flagBits, Suppressed: suppressed, LagMs: lagMs, FormatVersion: FormatVersion, Rung: rung, ThresholdVersion: version}
}

func accRecord(kind RecordKind, series uint64, a *acc, act uint8, rung uint8) Record {
	suppressed := a.count - 1
	if suppressed > math.MaxUint32 {
		suppressed = math.MaxUint32
	}
	// Rust uses saturating_sub(1).min(u32::MAX); count>=1 always, so above is equivalent.
	sk := NewSketch()
	if a.trackSketch {
		sk = a.sketch
	}
	return Record{
		Kind: kind, Series: series, FirstSeq: a.firstSeq, LastSeq: a.lastSeq,
		FirstEventNs: a.firstEventNs, LastEventNs: a.lastEventNs, FirstArrivalNs: a.firstArrival, LastArrivalNs: a.lastArrival,
		Value: a.lastValue, Count: a.count, Sum: a.sum, Min: a.min, Max: a.max, Sketch: sk,
		Verdict: verdictFor(a.flags, act, rung, uint32(suppressed), a.lagMs, a.version),
	}
}

func dropRecord(d *dropAcc, series uint64) Record {
	suppressed := d.count
	if suppressed > math.MaxUint32 {
		suppressed = math.MaxUint32
	}
	return Record{
		Kind: KindDropped, Series: series, FirstSeq: d.firstSeq, LastSeq: d.lastSeq,
		FirstEventNs: d.firstEventNs, LastEventNs: d.lastEventNs, FirstArrivalNs: d.firstArrival, LastArrivalNs: d.lastArrival,
		Value: math.NaN(), Count: d.count, Sum: 0, Min: math.NaN(), Max: math.NaN(), Sketch: NewSketch(),
		Verdict: verdictFor(d.flags, SAMPLE, 3, uint32(suppressed), d.lagMs, d.version),
	}
}

func emit(stats *Stats, sink Sink, r Record) {
	stats.Records++
	sink(r)
}

func flushPending(s *slot, stats *Stats, sink Sink) {
	if s.pend != nil {
		a := s.pend
		s.pend = nil
		if s.pendSummary {
			emit(stats, sink, accRecord(KindSummary, s.series, a, SUMMARISE, 2))
		} else {
			emit(stats, sink, accRecord(KindRun, s.series, a, DEDUP, 1))
		}
	}
}
func flushDrop(s *slot, stats *Stats, sink Sink) {
	if s.drop != nil {
		d := s.drop
		s.drop = nil
		emit(stats, sink, dropRecord(d, s.series))
	}
}

type Filter struct {
	table        *Table
	maxSeries    int
	index        map[uint64]uint32
	slots        []slot
	free         []uint32
	heap         []uint32
	globalWindow int64
	globalCount  uint64
	stats        Stats
}

func New(table *Table, maxSeries int) *Filter {
	if maxSeries < 1 {
		maxSeries = 1
	}
	return &Filter{table: table, maxSeries: maxSeries, index: map[uint64]uint32{}, globalWindow: math.MinInt64}
}

func (f *Filter) InstallTable(table *Table) { f.table = table }
func (f *Filter) TableVersion() uint16      { return f.table.Version() }
func (f *Filter) Stats() Stats              { return f.stats }
func (f *Filter) ActiveSeries() int         { return len(f.index) }
func (f *Filter) MaxSeries() int            { return f.maxSeries }

func (f *Filter) Observe(s Sample, sink Sink) {
	f.stats.Samples++
	table := f.table
	p := table.Params()
	arrival := s.ArrivalNs
	e := table.RepOf(s.Series)

	if idx, ok := f.index[e]; ok {
		if f.slots[idx].deadline < arrival {
			f.fireMissing(idx, sink)
		}
	}
	if e != s.Series {
		if idx, ok := f.index[s.Series]; ok {
			f.retireSlot(idx, sink)
		}
	}
	idx, ok := f.index[e]
	if !ok {
		if len(f.index) >= f.maxSeries {
			f.stats.OverCap++
			lagMs := lagMsOf(satSubI64(arrival, s.EventNs))
			a := accStart(s, UNCHECKED, lagMs, table.Version(), false)
			emit(&f.stats, sink, accRecord(KindSample, e, &a, ANNOTATE, 0))
			return
		}
		expected := table.ConfigFor(e).ExpectedIntervalNs
		idx = f.createSlot(e, expected)
	}
	cfg := table.ConfigFor(e)
	lagNs := satSubI64(arrival, s.EventNs)
	if lagNs < 0 {
		lagNs = 0
	}
	lagMs := lagMsOf(lagNs)

	gw := divEuclid(arrival, p.WindowNs)
	if gw != f.globalWindow {
		f.globalWindow = gw
		f.globalCount = 0
	}
	f.globalCount = satAddU64(f.globalCount, 1)
	globalOver := f.globalCount > uint64(p.GlobalBudget)

	fl, inOrder := f.judge(idx, s, cfg, p, lagNs)
	if inOrder {
		f.heapSet(idx)
	}
	version := table.Version()
	w := divEuclid(arrival, p.WindowNs)
	decay := false
	// Need slot pointer but flush helpers need stats; do window handling inline with direct slot access.
	sl := &f.slots[idx]
	if w != sl.window {
		flushPending(sl, &f.stats, sink)
		flushDrop(sl, &f.stats, sink)
		sl.window = w
		sl.winCount = 0
		decay = true
	}
	sl.winCount = satAddU32(sl.winCount, 1)
	target := rungFor(sl.winCount, cfg.Budget)
	if decay {
		decayed := sl.rung - 1
		if sl.rung == 0 {
			decayed = 0
		}
		if target > decayed {
			sl.rung = target
		} else {
			sl.rung = decayed
		}
	} else {
		if target > sl.rung {
			sl.rung = target
		}
	}
	if sl.winCount > cfg.Budget || globalOver {
		fl |= TOO_RAPID
	}
	if table.ColdValidAt(arrival) {
		fl |= table.ColdFlagsFor(e)
	} else {
		fl |= UNCHECKED
	}
	switch sl.rung {
	case 0:
		flushPending(sl, &f.stats, sink)
		flushDrop(sl, &f.stats, sink)
		a := accStart(s, fl, lagMs, version, false)
		act := PASS
		if fl != 0 {
			act = ANNOTATE
		}
		emit(&f.stats, sink, accRecord(KindSample, e, &a, act, 0))
	case 1:
		flushDrop(sl, &f.stats, sink)
		same := !sl.pendSummary && sl.pend != nil && math.Float64bits(sl.pend.lastValue) == math.Float64bits(s.Value)
		if same {
			sl.pend.add(s, fl, lagMs)
		} else {
			flushPending(sl, &f.stats, sink)
			a := accStart(s, fl, lagMs, version, false)
			sl.pend = &a
			sl.pendSummary = false
		}
	case 2:
		flushDrop(sl, &f.stats, sink)
		if sl.pend != nil && sl.pendSummary {
			sl.pend.add(s, fl, lagMs)
		} else {
			flushPending(sl, &f.stats, sink)
			a := accStart(s, fl, lagMs, version, true)
			sl.pend = &a
			sl.pendSummary = true
		}
	default:
		flushPending(sl, &f.stats, sink)
		keep := uint64(p.SampleKeep)
		if keep < 1 {
			keep = 1
		}
		k := sl.keepSeen
		sl.keepSeen = satAddU64(k, 1)
		if k%keep == 0 {
			a := accStart(s, fl, lagMs, version, false)
			if sl.drop != nil {
				d := sl.drop
				sl.drop = nil
				a.count = satAddU64(a.count, d.count)
				a.firstSeq = d.firstSeq
				a.firstEventNs = d.firstEventNs
				a.firstArrival = d.firstArrival
				a.flags |= d.flags
				if d.lagMs > a.lagMs {
					a.lagMs = d.lagMs
				}
			}
			emit(&f.stats, sink, accRecord(KindSample, e, &a, SAMPLE, 3))
		} else if sl.drop == nil {
			d := dropStart(s, fl, lagMs, version)
			sl.drop = &d
		} else {
			sl.drop.add(s, fl, lagMs)
		}
	}
}

func (f *Filter) judge(idx uint32, s Sample, cfg SeriesConfig, p Params, lagNs int64) (uint16, bool) {
	sl := &f.slots[idx]
	finite := !math.IsNaN(s.Value) && !math.IsInf(s.Value, 0)
	var fl uint16
	if !finite || s.Value < cfg.Lo || s.Value > cfg.Hi {
		fl |= CORRUPT
	}
	if finite && (s.Value < cfg.TypeMin || s.Value > cfg.TypeMax) {
		fl |= OVERFLOW
	}
	if finite && sl.prevValid {
		if math.Abs(s.Value-sl.prev) > cfg.MaxStep {
			fl |= CORRUPT
		}
		if cfg.Monotonic && s.Value < sl.prev {
			fl |= OVERFLOW
		}
	}
	inOrder := sl.seen == 0 || (s.Seq > sl.lastSeq && s.EventNs >= sl.lastEvent)
	if !inOrder {
		fl |= OUT_OF_ORDER
		return fl, false
	}
	if sl.seen > 0 {
		interval := satSubI64(s.ArrivalNs, sl.lastArrival)
		eNs := sl.expected
		if eNs < 1 {
			eNs = 1
		}
		warm := sl.seen >= p.Warmup
		deadlineSpan := satMulI64(int64(p.MissingFactor), eNs)
		late := warm && interval > int64(p.InfrequentFactor)*eNs && interval <= deadlineSpan
		// Rust: infrequent_factor * e_ns uses saturating_mul; if overflow would differ, but factors are small. Use satMul for safety.
		late = warm && interval > satMulI64(int64(p.InfrequentFactor), eNs) && interval <= deadlineSpan
		silent := interval > deadlineSpan
		if late {
			fl |= INFREQUENT
			sl.infreqStreak = satAddU32(sl.infreqStreak, 1)
			if sl.infreqStreak >= p.InfreqRelearn {
				v := interval
				if v < 1 {
					v = 1
				}
				sl.expected = v
				sl.infreqStreak = 0
			}
		} else {
			sl.infreqStreak = 0
			floor := cfg.ExpectedIntervalNs / 2
			if !silent && interval >= floor {
				v := eNs + (satSubI64(interval, eNs) >> 3)
				if v < 1 {
					v = 1
				}
				sl.expected = v
			}
		}
	}
	if sl.seen >= p.Warmup && lagNs > satMulI64(int64(p.DelayedFactor), sl.lagBase) && satSubI64(lagNs, sl.lagBase) > p.LagMarginNs {
		fl |= DELAYED
	}
	if sl.seen == 0 {
		sl.lagBase = lagNs
	} else {
		sl.lagBase = sl.lagBase + ((lagNs - sl.lagBase) >> 3)
	}
	sl.seen = satAddU32(sl.seen, 1)
	sl.lastArrival = s.ArrivalNs
	sl.lastEvent = s.EventNs
	sl.lastSeq = s.Seq
	if finite {
		sl.prev = s.Value
	}
	sl.prevValid = finite
	exp := sl.expected
	if exp < 1 {
		exp = 1
	}
	sl.deadline = satAddI64(s.ArrivalNs, satMulI64(int64(p.MissingFactor), exp))
	return fl, true
}

func (f *Filter) Tick(nowNs int64, sink Sink) {
	for len(f.heap) > 0 {
		idx := f.heap[0]
		if f.slots[idx].deadline < nowNs {
			f.fireMissing(idx, sink)
		} else {
			break
		}
	}
}

func (f *Filter) Retire(series uint64, sink Sink) {
	if idx, ok := f.index[series]; ok {
		f.retireSlot(idx, sink)
	}
}

func (f *Filter) Flush(sink Sink) {
	type pair struct {
		id  uint64
		idx uint32
	}
	var ids []pair
	for id, idx := range f.index {
		ids = append(ids, pair{id, idx})
	}
	sort.Slice(ids, func(i, j int) bool { return ids[i].id < ids[j].id })
	for _, pr := range ids {
		sl := &f.slots[pr.idx]
		flushPending(sl, &f.stats, sink)
		flushDrop(sl, &f.stats, sink)
	}
}

func (f *Filter) createSlot(series uint64, expected int64) uint32 {
	sl := slot{series: series, expected: expected, deadline: math.MaxInt64, heapPos: noneHeapPos, window: math.MinInt64, prev: math.NaN()}
	var idx uint32
	if len(f.free) > 0 {
		idx = f.free[len(f.free)-1]
		f.free = f.free[:len(f.free)-1]
		f.slots[idx] = sl
	} else {
		f.slots = append(f.slots, sl)
		idx = uint32(len(f.slots) - 1)
	}
	f.index[series] = idx
	return idx
}

func (f *Filter) fireMissing(idx uint32, sink Sink) {
	f.heapRemove(idx)
	version := f.table.Version()
	sl := &f.slots[idx]
	flushPending(sl, &f.stats, sink)
	flushDrop(sl, &f.stats, sink)
	deadline := sl.deadline
	r := Record{
		Kind: KindMissing, Series: sl.series, FirstSeq: sl.lastSeq, LastSeq: sl.lastSeq,
		FirstEventNs: sl.lastEvent, LastEventNs: sl.lastEvent, FirstArrivalNs: deadline, LastArrivalNs: deadline,
		Value: math.NaN(), Count: 1, Sum: 0, Min: math.NaN(), Max: math.NaN(), Sketch: NewSketch(),
		Verdict: verdictFor(MISSING, ANNOTATE, sl.rung, 0, 0, version),
	}
	sl.deadline = math.MaxInt64
	f.stats.Missing++
	emit(&f.stats, sink, r)
}

func (f *Filter) retireSlot(idx uint32, sink Sink) {
	f.heapRemove(idx)
	sl := &f.slots[idx]
	flushPending(sl, &f.stats, sink)
	flushDrop(sl, &f.stats, sink)
	series := sl.series
	sl.deadline = math.MaxInt64
	delete(f.index, series)
	f.free = append(f.free, idx)
	f.stats.Retired++
}

func (f *Filter) less(a, b uint32) bool {
	sa := f.slots[a]
	sb := f.slots[b]
	if sa.deadline != sb.deadline {
		return sa.deadline < sb.deadline
	}
	return sa.series < sb.series
}
func (f *Filter) swapHeap(i, j int) {
	f.heap[i], f.heap[j] = f.heap[j], f.heap[i]
	a := f.heap[i]
	b := f.heap[j]
	f.slots[a].heapPos = uint32(i)
	f.slots[b].heapPos = uint32(j)
}
func (f *Filter) siftUp(i int) {
	for i > 0 {
		parent := (i - 1) / 2
		if f.less(f.heap[i], f.heap[parent]) {
			f.swapHeap(i, parent)
			i = parent
		} else {
			break
		}
	}
}
func (f *Filter) siftDown(i int) {
	n := len(f.heap)
	for {
		l := 2*i + 1
		if l >= n {
			break
		}
		r := l + 1
		m := l
		if r < n && f.less(f.heap[r], f.heap[l]) {
			m = r
		}
		if f.less(f.heap[m], f.heap[i]) {
			f.swapHeap(i, m)
			i = m
		} else {
			break
		}
	}
}
func (f *Filter) heapSet(idx uint32) {
	pos := f.slots[idx].heapPos
	if pos == noneHeapPos {
		f.heap = append(f.heap, idx)
		i := len(f.heap) - 1
		f.slots[idx].heapPos = uint32(i)
		f.siftUp(i)
	} else {
		f.siftUp(int(pos))
		f.siftDown(int(f.slots[idx].heapPos))
	}
}
func (f *Filter) heapRemove(idx uint32) {
	pos := f.slots[idx].heapPos
	if pos == noneHeapPos {
		return
	}
	p := int(pos)
	last := len(f.heap) - 1
	if p != last {
		f.swapHeap(p, last)
	}
	f.heap = f.heap[:len(f.heap)-1]
	f.slots[idx].heapPos = noneHeapPos
	if p < len(f.heap) {
		moved := f.heap[p]
		f.siftUp(p)
		f.siftDown(int(f.slots[moved].heapPos))
	}
}
