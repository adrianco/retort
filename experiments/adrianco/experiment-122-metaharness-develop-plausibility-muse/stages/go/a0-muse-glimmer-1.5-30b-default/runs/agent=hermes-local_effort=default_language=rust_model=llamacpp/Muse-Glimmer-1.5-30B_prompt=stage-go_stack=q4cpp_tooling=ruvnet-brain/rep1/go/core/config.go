package core

import (
	"errors"
	"fmt"
	"math"
	"sort"
)

type TableError struct{ Msg string }

func (e *TableError) Error() string { return e.Msg }

type Params struct {
	WindowNs         int64
	GlobalBudget     uint32
	SampleKeep       uint32
	MissingFactor    uint32
	InfrequentFactor uint32
	DelayedFactor    uint32
	LagMarginNs      int64
	Warmup           uint32
	InfreqRelearn    uint32
}

func DefaultParams() Params {
	return Params{WindowNs: 1000000000, GlobalBudget: 1000, SampleKeep: 8, MissingFactor: 6, InfrequentFactor: 3, DelayedFactor: 2, LagMarginNs: 200000000, Warmup: 4, InfreqRelearn: 4}
}

type SeriesConfig struct {
	ExpectedIntervalNs int64
	Lo                 float64
	Hi                 float64
	TypeMin            float64
	TypeMax            float64
	Monotonic          bool
	MaxStep            float64
	Budget             uint32
}

func DefaultSeriesConfig() SeriesConfig {
	return SeriesConfig{ExpectedIntervalNs: 1000000000, Lo: math.Inf(-1), Hi: math.Inf(1), TypeMin: math.Inf(-1), TypeMax: math.Inf(1), MaxStep: math.Inf(1), Budget: 20}
}

func checkConfig(c SeriesConfig, what string) error {
	if c.ExpectedIntervalNs <= 0 {
		return &TableError{fmt.Sprintf("%s: expected_interval_ns must be > 0", what)}
	}
	if math.IsNaN(c.Lo) || math.IsNaN(c.Hi) || c.Lo > c.Hi {
		return &TableError{fmt.Sprintf("%s: need lo <= hi, neither NaN", what)}
	}
	if math.IsNaN(c.TypeMin) || math.IsNaN(c.TypeMax) || c.TypeMin > c.TypeMax {
		return &TableError{fmt.Sprintf("%s: need type_min <= type_max, neither NaN", what)}
	}
	if math.IsNaN(c.MaxStep) || c.MaxStep < 0 {
		return &TableError{fmt.Sprintf("%s: max_step must be >= 0 or +Inf", what)}
	}
	if c.Budget == 0 {
		return &TableError{fmt.Sprintf("%s: budget must be >= 1", what)}
	}
	return nil
}

func checkParams(p Params) error {
	if p.WindowNs <= 0 {
		return errors.New("window_ns must be > 0")
	}
	if p.GlobalBudget == 0 || p.SampleKeep == 0 || p.InfreqRelearn == 0 {
		return errors.New("global_budget, sample_keep and infreq_relearn must be >= 1")
	}
	if p.MissingFactor == 0 || p.InfrequentFactor == 0 || p.DelayedFactor == 0 {
		return errors.New("missing_factor, infrequent_factor and delayed_factor must be >= 1")
	}
	if p.LagMarginNs < 0 {
		return errors.New("lag_margin_ns must be >= 0")
	}
	return nil
}

type TableBuilder struct {
	Version          uint16
	Params           Params
	Default          SeriesConfig
	Classes          map[uint16]SeriesConfig
	Members          map[uint64]uint16
	Series           map[uint64]SeriesConfig
	Clusters         map[uint64]uint32
	ColdValidUntilNs *int64
	ColdFlags        map[uint64]uint16
}

func NewTableBuilder(version uint16) *TableBuilder {
	return &TableBuilder{
		Version: version, Params: DefaultParams(), Default: DefaultSeriesConfig(),
		Classes: map[uint16]SeriesConfig{}, Members: map[uint64]uint16{},
		Series: map[uint64]SeriesConfig{}, Clusters: map[uint64]uint32{}, ColdFlags: map[uint64]uint16{},
	}
}

func sortedUint64Keys[V any](m map[uint64]V) []uint64 {
	ks := make([]uint64, 0, len(m))
	for k := range m {
		ks = append(ks, k)
	}
	sort.Slice(ks, func(i, j int) bool { return ks[i] < ks[j] })
	return ks
}
func sortedUint16Keys[V any](m map[uint16]V) []uint16 {
	ks := make([]uint16, 0, len(m))
	for k := range m {
		ks = append(ks, k)
	}
	sort.Slice(ks, func(i, j int) bool { return ks[i] < ks[j] })
	return ks
}
func sortedUint32Keys[V any](m map[uint32]V) []uint32 {
	ks := make([]uint32, 0, len(m))
	for k := range m {
		ks = append(ks, k)
	}
	sort.Slice(ks, func(i, j int) bool { return ks[i] < ks[j] })
	return ks
}

func (b *TableBuilder) Build() (*Table, error) {
	if err := checkParams(b.Params); err != nil {
		return nil, err
	}
	if err := checkConfig(b.Default, "default"); err != nil {
		return nil, err
	}
	for _, id := range sortedUint16Keys(b.Classes) {
		if err := checkConfig(b.Classes[id], fmt.Sprintf("class %d", id)); err != nil {
			return nil, err
		}
	}
	for _, s := range sortedUint64Keys(b.Members) {
		if _, ok := b.Classes[b.Members[s]]; !ok {
			return nil, &TableError{fmt.Sprintf("series %d: unknown class %d", s, b.Members[s])}
		}
	}
	for _, s := range sortedUint64Keys(b.Series) {
		if err := checkConfig(b.Series[s], fmt.Sprintf("series %d", s)); err != nil {
			return nil, err
		}
	}
	for _, s := range sortedUint64Keys(b.ColdFlags) {
		if b.ColdFlags[s]&^HazardMask != 0 {
			return nil, &TableError{fmt.Sprintf("series %d: cold flags outside hazard bits 0..9", s)}
		}
	}
	smallest := map[uint32]uint64{}
	for _, s := range sortedUint64Keys(b.Clusters) {
		if _, ok := smallest[b.Clusters[s]]; !ok {
			smallest[b.Clusters[s]] = s
		}
	}
	reps := map[uint64]uint64{}
	for s, c := range b.Clusters {
		reps[s] = smallest[c]
	}
	return &Table{
		version: b.Version, params: b.Params, def: b.Default,
		classes: b.Classes, members: b.Members, series: b.Series, reps: reps,
		coldValidUntilNs: b.ColdValidUntilNs, coldFlags: b.ColdFlags,
	}, nil
}

type Table struct {
	version          uint16
	params           Params
	def              SeriesConfig
	classes          map[uint16]SeriesConfig
	members          map[uint64]uint16
	series           map[uint64]SeriesConfig
	reps             map[uint64]uint64
	coldValidUntilNs *int64
	coldFlags        map[uint64]uint16
}

func DefaultTable(version uint16) *Table {
	t, err := NewTableBuilder(version).Build()
	if err != nil {
		panic(err)
	}
	return t
}

func (t *Table) Version() uint16 { return t.version }
func (t *Table) Params() Params  { return t.params }

func (t *Table) ConfigFor(series uint64) SeriesConfig {
	if c, ok := t.series[series]; ok {
		return c
	}
	if class, ok := t.members[series]; ok {
		if c, ok := t.classes[class]; ok {
			return c
		}
	}
	return t.def
}
func (t *Table) RepOf(series uint64) uint64 {
	if len(t.reps) == 0 {
		return series
	}
	if r, ok := t.reps[series]; ok {
		return r
	}
	return series
}
func (t *Table) HasClusters() bool { return len(t.reps) > 0 }
func (t *Table) ColdValidAt(arrivalNs int64) bool {
	return t.coldValidUntilNs != nil && arrivalNs <= *t.coldValidUntilNs
}
func (t *Table) ColdFlagsFor(series uint64) uint16 {
	return t.coldFlags[series]
}
