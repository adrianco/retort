// Copyright 2026 Plausibility Authors
// SPDX-License-Identifier: Apache-2.0

// Package core implements the plausibility hot path (SPEC.md sections 3-6).
package core

import (
	"math"
)

// Sample is one input sample.
type Sample struct {
	Series     uint64
	EventNs    int64
	ArrivalNs  int64
	Seq        *uint64
	Value      float64
}

// RecordKind represents the type of record.
type RecordKind uint8

const (
	RecordKindSample RecordKind = iota
	RecordKindRun
	RecordKindSummary
	RecordKindMissing
)

func (k RecordKind) Name() string {
	switch k {
	case RecordKindSample:
		return "sample"
	case RecordKindRun:
		return "run"
	case RecordKindSummary:
		return "summary"
	case RecordKindMissing:
		return "missing"
	default:
		return "unknown"
	}
}

// Record is one output record: a verdict plus the values it stands for.
type Record struct {
	Kind          RecordKind
	Series        uint64
	TFirstNs      int64
	TLastNs       int64
	EventNs       int64
	Value         float64
	Count         uint32
	Sum           float64
	Min           float64
	Max           float64
	Sketch        *Sketch
	Verdict       *Verdict
}

// Sink receives output records.
type Sink interface {
	Emit(*Record)
}

// Stats holds filter counters.
type Stats struct {
	Samples          uint64
	Records          uint64
	OverCapSamples   uint64
	MissingFired     uint64
	Series           uint32
}

type Pending uint8

const (
	PendingNone    Pending = iota
	PendingRun
	PendingSummary
	PendingDropped
)

type Agg struct {
	Count      uint32
	Sum        float64
	Min        float64
	Max        float64
	Last       float64
	TFirst     int64
	TLast      int64
	EventLast  int64
	Flags      uint16
	LagMs      uint32
	Rung       Rung
	Sketch     *Sketch
}

var emptyAgg = Agg{
	Sum:    0.0,
	Min:    float64Nan(),
	Max:    float64Nan(),
	Last:   float64Nan(),
	Sketch: NewSketch(),
}

func (a *Agg) Start(s *Sample, f uint16, lagMs uint32, rung Rung) {
	*a = emptyAgg
	a.Count = 1
	a.Sum = s.Value
	a.Min = s.Value
	a.Max = s.Value
	a.Last = s.Value
	a.TFirst = s.ArrivalNs
	a.TLast = s.ArrivalNs
	a.EventLast = s.EventNs
	a.Flags = f
	a.LagMs = lagMs
	a.Rung = rung
	a.Sketch.Add(s.Value)
}

func (a *Agg) Add(s *Sample, f uint16, lagMs uint32) {
	v := s.Value
	a.Count++
	a.Sum += v
	// min/max ignore NaN; NaN only if every value was NaN.
	if !math.IsNaN(v) {
		if math.IsNaN(a.Min) || v < a.Min {
			a.Min = v
		}
		if math.IsNaN(a.Max) || v > a.Max {
			a.Max = v
		}
	}
	a.Last = v
	a.TLast = s.ArrivalNs
	a.EventLast = s.EventNs
	a.Flags |= f
	if lagMs > a.LagMs {
		a.LagMs = lagMs
	}
	a.Sketch.Add(v)
}

type SeriesState struct {
	ID                uint64
	Cfg               *SeriesConfig
	Budget            uint32
	HasLast           bool
	LastEventNs       int64
	HasSeq            bool
	LastSeq           uint64
	HasValue          bool
	LastValue         float64
	DeadlineNs        int64
	Armed             bool
	WSlot             uint32
	WPrev             uint32
	WNext             uint32
	WindowInit        bool
	Window            int64
	WindowCount       uint32
	Rung              Rung
	SampleCtr         uint32
	Pending           Pending
	Agg               *Agg
}

const (
	WheelSlots   = 1024
	WheelResNs   = 100_000_000 // 100ms
	MaxSeriesCap = 1024
)

// Filter is the plausibility hot path.
type Filter struct {
	Table             *ThresholdTable
	MaxSeries         int
	Index             []uint32 // open addressing, power-of-two size
	Mask              int
	States            []*SeriesState
	Wheel             []uint32 // head per slot
	WheelCursor       int64
	WheelStarted      bool
	Scratch           []uint32
	GlobalWindow      int64
	GlobalInit        bool
	GlobalCount       uint32
	Stats             *Stats
}

func NewFilter(table *ThresholdTable, maxSeries int) *Filter {
	maxSeries = min(maxSeries, int(uint32Max())-1)
	size := 1
	for size < maxSeries*2 {
		size *= 2
	}
	if size < 1 {
		size = 1
	}
	return &Filter{
		Table:     table,
		MaxSeries: maxSeries,
		Index:     make([]uint32, size),
		Mask:      size - 1,
		States:    make([]*SeriesState, 0, maxSeries),
		Wheel:     make([]uint32, WheelSlots),
		Scratch:   make([]uint32, 0, maxSeries),
		Stats:     &Stats{},
	}
}

func (f *Filter) TableRef() *ThresholdTable {
	return f.Table
}

func (f *Filter) SetTable(table *ThresholdTable) {
	f.Table = table
	for _, s := range f.States {
		s.Budget = table.Budget(s.Cfg)
	}
}

func (f *Filter) StatsRef() *Stats {
	s := *f.Stats
	s.Series = uint32(len(f.States))
	return &s
}

func hash(id uint64) uint64 {
	x := id ^ (id >> 33)
	return x * 0x9E3779B97F4A7C15
}

func (f *Filter) Find(id uint64) int {
	i := int(hash(id) & uint64(f.Mask))
	for {
		e := f.Index[i]
		if e == uint32Max() {
			return -1
		}
		if f.States[e].ID == id {
			return int(e)
		}
		i = (i + 1) & f.Mask
	}
}

func (f *Filter) FindOrInsert(id uint64, cfg *SeriesConfig) int {
	i := int(hash(id) & uint64(f.Mask))
	for {
		e := f.Index[i]
		if e == uint32Max() {
			break
		}
		if f.States[e].ID == id {
			return int(e)
		}
		i = (i + 1) & f.Mask
	}
	if len(f.States) >= f.MaxSeries {
		return -1
	}
	if cfg == nil {
		cfg = &f.Table.DefaultSeries
	}
	idx := len(f.States)
	f.States = append(f.States, &SeriesState{
		ID:     id,
		Cfg:    cfg,
		Budget: f.Table.Budget(cfg),
		Agg:    &Agg{},
	})
	f.Index[i] = uint32(idx)
	return idx
}

func (f *Filter) Register(id uint64, cfg *SeriesConfig) bool {
	i := f.FindOrInsert(id, cfg)
	if i < 0 {
		return false
	}
	f.States[i].Cfg = cfg
	f.States[i].Budget = f.Table.Budget(cfg)
	return true
}

func (f *Filter) coldFlags(t int64) uint16 {
	if f.Table.ColdMode == ColdModeDisabled {
		return 0
	}
	if t > f.Table.ColdValidUntilNs {
		return FlagUnchecked
	}
	return 0
}

func (f *Filter) verdict(flg uint16, action Action, suppressed uint32, lagMs uint32, rung Rung) *Verdict {
	return &Verdict{
		Confidence:      Confidence(flg, &f.Table.Penalties),
		Action:          action,
		Flags:           flg,
		Suppressed:      suppressed,
		LagMs:           lagMs,
		FormatVersion:   FormatVersion,
		Rung:            rung,
		ThresholdVersion: f.Table.Version,
	}
}

func (f *Filter) wheelUnlink(i int) {
	s := f.States[i]
	slot, prev, next := s.WSlot, s.WPrev, s.WNext
	if slot == uint32Max() {
		return
	}
	if prev == uint32Max() {
		f.Wheel[slot] = next
	} else {
		f.States[prev].WNext = next
	}
	if next != uint32Max() {
		f.States[next].WPrev = prev
	}
	s.WSlot = uint32Max()
	s.WPrev = uint32Max()
	s.WNext = uint32Max()
}

func (f *Filter) wheelArm(i int, deadline int64) {
	abs := deadline / WheelResNs
	if abs < f.WheelCursor {
		abs = f.WheelCursor
	}
	slot := int(abs % WheelSlots)
	s := f.States[i]
	if s.WSlot == uint32(slot) {
		return
	}
	f.wheelUnlink(i)
	head := f.Wheel[slot]
	if head != uint32Max() {
		f.States[head].WPrev = uint32(i)
	}
	s.DeadlineNs = deadline
	s.Armed = true
	s.WSlot = uint32(slot)
	s.WPrev = uint32Max()
	s.WNext = head
	f.Wheel[slot] = uint32(i)
}

func (f *Filter) closePending(i int, out Sink) {
	st := f.States[i]
	pend := st.Pending
	if pend == PendingNone {
		return
	}
	st.Pending = PendingNone
	a := st.Agg
	id := st.ID
	var kind RecordKind
	var action Action
	switch pend {
	case PendingRun:
		kind = RecordKindRun
		action = ActionDedup
	case PendingSummary, PendingDropped:
		kind = RecordKindSummary
		action = ActionSummarise
		if pend == PendingDropped {
			action = ActionSample
		}
	}
	flg := a.Flags
	if a.Count > 1 {
		flg |= FlagSummarised
	}
	var lagMs uint32
	if kind == RecordKindMissing {
		lagMs = lagMsOf(a.TFirst - a.EventLast)
	} else {
		lagMs = a.LagMs
	}
	r := &Record{
		Kind:     kind,
		Series:   id,
		TFirstNs: a.TFirst,
		TLastNs:  a.TLast,
		EventNs:  a.EventLast,
		Value:    a.Last,
		Count:    a.Count,
		Sum:      a.Sum,
		Min:      a.Min,
		Max:      a.Max,
		Sketch:   a.Sketch,
		Verdict:  f.verdict(flg, action, a.Count-1, lagMs, a.Rung),
	}
	f.Stats.Records++
	out.Emit(r)
}

func (f *Filter) observe(s *Sample, out Sink) {
	f.Stats.Samples++
	t := f.Table
	windowNs := t.WindowNs
	if windowNs <= 0 {
		windowNs = 1
	}

	// 1. global window
	gw := s.ArrivalNs / windowNs
	if !f.GlobalInit || gw > f.GlobalWindow {
		f.GlobalInit = true
		f.GlobalWindow = gw
		f.GlobalCount = 0
	}
	f.GlobalCount++
	globalRapid := f.GlobalCount > t.GlobalBudget

	lagNs := s.ArrivalNs - s.EventNs
	if lagNs < 0 {
		lagNs = 0
	}
	lagMs := lagMsOf(lagNs)
	cold := f.coldFlags(s.ArrivalNs)

	// 2. series lookup
	i := f.FindOrInsert(s.Series, nil)
	if i < 0 {
		f.Stats.OverCapSamples++
		f.Stats.Records++
		flg := FlagUnchecked | cold
		r := &Record{
			Kind:     RecordKindSample,
			Series:   s.Series,
			TFirstNs: s.ArrivalNs,
			TLastNs:  s.ArrivalNs,
			EventNs:  s.EventNs,
			Value:    s.Value,
			Count:    1,
			Sum:      s.Value,
			Min:      s.Value,
			Max:      s.Value,
			Sketch:   NewSketch(),
			Verdict:  f.verdict(flg, ActionAnnotate, 0, lagMs, RungPass),
		}
		out.Emit(r)
		return
	}

	st := f.States[i]
	cfg := st.Cfg
	flg := cold

	// 3a. lag (hazard 8) and clock skew
	if lagNs > cfg.MaxLagNs {
		flg |= FlagDelayed
	}
	if lagNs < cfg.MaxSkewNs*-1 {
		flg |= FlagCorrupted
	}

	// 3b. order (hazard 5)
	ooo := false
	if s.Seq != nil {
		if st.HasSeq && *s.Seq <= st.LastSeq {
			ooo = true
		}
	}
	if st.HasLast && s.EventNs < st.LastEventNs {
		ooo = true
	}
	if ooo {
		flg |= FlagOutOfOrder
	}

	// 3c. value (hazards 3 and 4)
	v := s.Value
	valueOk := false
	if math.IsNaN(v) {
		flg |= FlagCorrupted
	} else if math.IsInf(v, 0) {
		flg |= FlagOverflow
	} else if cfg.Kind == KindCounter && v < 0 {
		flg |= FlagOverflow
	} else if v < cfg.Min || v > cfg.Max {
		flg |= FlagCorrupted
	} else {
		valueOk = true
		switch cfg.Kind {
		case KindCounter:
			if st.HasValue && !ooo && v < st.LastValue {
				flg |= FlagOverflow
			}
		case KindGauge:
			if st.HasValue && !ooo && math.Abs(v-st.LastValue) > cfg.MaxStep {
				flg |= FlagCorrupted
			}
		}
	}

	// 3d. interval (hazard 7)
	if st.HasLast && !ooo {
		gap := s.EventNs - st.LastEventNs
		if gap > t.InfrequentFactor*cfg.ExpectedIntervalNs {
			flg |= FlagInfrequent
		}
	}

	// 3e. window and ladder (hazard 6, ADR 6)
	w := s.ArrivalNs / windowNs
	init, curW := st.WindowInit, st.Window
	if !init || w > curW {
		f.closePending(i, out)
		if init {
			elapsed := w - curW
			down := elapsed
			if elapsed > 3 {
				down = 3
			}
			r := st.Rung - Rung(down)
			if r != st.Rung && r >= RungPass && r <= RungSample {
				st.Rung = r
				st.SampleCtr = 0
			}
		}
		st.WindowInit = true
		st.Window = w
		st.WindowCount = 0
	}
	st.WindowCount++
	tgt := targetRung(st.WindowCount, st.Budget)
	if st.WindowCount > st.Budget || globalRapid {
		flg |= FlagTooRapid
	}
	if tgt > st.Rung {
		f.closePending(i, out)
		st.Rung = tgt
		st.SampleCtr = 0
	}

	// 4. update order/value state
	if !ooo {
		st.HasLast = true
		st.LastEventNs = s.EventNs
		if s.Seq != nil {
			st.HasSeq = true
			st.LastSeq = *s.Seq
		}
		if valueOk {
			st.HasValue = true
			st.LastValue = v
		}
	}

	// 5. staleness deadline (hazard 1)
	deadline := s.ArrivalNs + t.MissingFactor*cfg.ExpectedIntervalNs
	if !f.WheelStarted {
		f.WheelStarted = true
		f.WheelCursor = s.ArrivalNs / WheelResNs
	}
	f.wheelArm(i, deadline)

	// 6. emit according to rung
	rung := st.Rung
	switch rung {
	case RungPass:
		action := ActionAnnotate
		if flg == 0 {
			action = ActionPass
		}
		f.emitSample(s, flg, action, 0, lagMs, rung, out)
	case RungDedup:
		if st.Pending == PendingRun && st.Agg.Last == v {
			st.Agg.Add(s, flg, lagMs)
		} else {
			f.closePending(i, out)
			st.Pending = PendingRun
			st.Agg.Start(s, flg, lagMs, rung)
		}
	case RungSummarise:
		if st.Pending == PendingSummary {
			st.Agg.Add(s, flg, lagMs)
		} else {
			st.Pending = PendingSummary
			st.Agg.Start(s, flg, lagMs, rung)
		}
	case RungSample:
		keep := t.SampleKeep
		if keep == 0 {
			keep = 1
		}
		ctr := st.SampleCtr
		st.SampleCtr = (ctr + 1) % keep
		if ctr == 0 {
			ff := flg
			sup := uint32(0)
			lag := lagMs
			if st.Pending == PendingDropped {
				st.Pending = PendingNone
				ff |= st.Agg.Flags
				sup = st.Agg.Count
				if st.Agg.LagMs > lagMs {
					lag = st.Agg.LagMs
				}
			}
			if sup > 0 {
				ff |= FlagSummarised
			}
			f.emitSample(s, ff, ActionSample, sup, lag, rung, out)
		} else if st.Pending == PendingDropped {
			st.Agg.Add(s, flg, lagMs)
		} else {
			st.Pending = PendingDropped
			st.Agg.Start(s, flg, lagMs, rung)
		}
	}
}

func (f *Filter) emitSample(s *Sample, flg uint16, action Action, suppressed uint32, lagMs uint32, rung Rung, out Sink) {
	sk := NewSketch()
	sk.Add(s.Value)
	r := &Record{
		Kind:     RecordKindSample,
		Series:   s.Series,
		TFirstNs: s.ArrivalNs,
		TLastNs:  s.ArrivalNs,
		EventNs:  s.EventNs,
		Value:    s.Value,
		Count:    1,
		Sum:      s.Value,
		Min:      s.Value,
		Max:      s.Value,
		Sketch:   sk,
		Verdict:  f.verdict(flg, action, suppressed, lagMs, rung),
	}
	f.Stats.Records++
	out.Emit(r)
}

func (f *Filter) tick(nowNs int64, out Sink) {
	target := nowNs / WheelResNs
	if !f.WheelStarted {
		f.WheelStarted = true
		f.WheelCursor = target
		return
	}
	if target < f.WheelCursor {
		return
	}
	span := target - f.WheelCursor + 1
	if span > WheelSlots {
		span = WheelSlots
	}
	f.Scratch = f.Scratch[:0]
	for k := int64(0); k < span; k++ {
		slot := int((f.WheelCursor + k) % WheelSlots)
		e := f.Wheel[slot]
		for e != uint32Max() {
			st := f.States[e]
			next := st.WNext
			if st.Armed && st.DeadlineNs <= nowNs {
				f.wheelUnlink(int(e))
				st.Armed = false
				f.Scratch = append(f.Scratch, e)
			}
			e = next
		}
	}
	f.WheelCursor = target
	// Sort by (deadline, id)
	for i := 0; i < len(f.Scratch)-1; i++ {
		for j := i + 1; j < len(f.Scratch); j++ {
			si := f.States[f.Scratch[i]]
			sj := f.States[f.Scratch[j]]
			if si.DeadlineNs > sj.DeadlineNs || (si.DeadlineNs == sj.DeadlineNs && si.ID > sj.ID) {
				f.Scratch[i], f.Scratch[j] = f.Scratch[j], f.Scratch[i]
			}
		}
	}
	for _, k := range f.Scratch {
		i := int(k)
		f.closePending(i, out)
		st := f.States[i]
		dl := st.DeadlineNs
		flg := FlagMissing | f.coldFlags(dl)
		r := &Record{
			Kind:     RecordKindMissing,
			Series:   st.ID,
			TFirstNs: dl,
			TLastNs:  dl,
			EventNs:  st.LastEventNs,
			Value:    float64Nan(),
			Count:    0,
			Sum:      0,
			Min:      float64Nan(),
			Max:      float64Nan(),
			Sketch:   NewSketch(),
			Verdict:  f.verdict(flg, ActionAnnotate, 0, lagMsOf(dl-st.LastEventNs), st.Rung),
		}
		f.Stats.Records++
		f.Stats.MissingFired++
		out.Emit(r)
	}
	f.Scratch = f.Scratch[:0]
}

func (f *Filter) Flush(out Sink) {
	for i := 0; i < len(f.States); i++ {
		f.closePending(i, out)
	}
}

func (f *Filter) Contains(id uint64) bool {
	return f.Find(id) >= 0
}

func (f *Filter) RungOf(id uint64) Rung {
	i := f.Find(id)
	if i < 0 {
		return RungPass
	}
	return f.States[i].Rung
}

func targetRung(count, budget uint32) Rung {
	b := float64(budget)
	c := float64(count)
	if c <= b {
		return RungPass
	} else if c <= 4*b {
		return RungDedup
	} else if c <= 16*b {
		return RungSummarise
	} else {
		return RungSample
	}
}

func lagMsOf(lagNs int64) uint32 {
	if lagNs <= 0 {
		return 0
	}
	ms := lagNs / 1_000_000
	if ms > math.MaxUint32 {
		return math.MaxUint32
	}
	return uint32(ms)
}

func float64Nan() float64 { return math.NaN() }
