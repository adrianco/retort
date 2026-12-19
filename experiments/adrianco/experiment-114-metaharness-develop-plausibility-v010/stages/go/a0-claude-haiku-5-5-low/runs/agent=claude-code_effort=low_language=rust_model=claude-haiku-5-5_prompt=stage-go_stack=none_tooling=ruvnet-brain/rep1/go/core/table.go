package core

import (
	"fmt"
	"slices"
)

// Entry configures one series: an inline config, or a reference to a class (SPEC 6).
type Entry struct {
	// Config is the inline configuration. When nil, the entry refers to Class.
	Config *SeriesConfig
	Class  int
}

// SeriesEntry is one element of TableSpec.Series.
type SeriesEntry struct {
	ID    uint64
	Entry Entry
}

// ClusterEntry maps a series id to a cluster (ADR 20).
type ClusterEntry struct {
	ID      uint64
	Cluster uint32
}

// ColdEntry sets cold-path bits for a series (SPEC 6).
type ColdEntry struct {
	ID    uint64
	Flags uint16
}

// TableSpec is the input to a threshold table, as the cold path publishes it.
type TableSpec struct {
	Version          uint16
	ColdValidUntilNs *int64
	Default          SeriesConfig
	Classes          []SeriesConfig
	Series           []SeriesEntry
	Clusters         []ClusterEntry
	ColdFlags        []ColdEntry
}

// Resolved is the effective series, config index and cold bits of an id.
type Resolved struct {
	Eff  uint64
	Cfg  uint32
	Cold uint16
}

// Table is an immutable, validated threshold table (SPEC 6). Built off the hot path, read on it.
type Table struct {
	Version          uint16
	ColdValidUntilNs *int64
	configs          []SeriesConfig
	index            map[uint64]Resolved
}

// BuildTable validates a spec and precomputes one entry per mentioned id (SPEC 6.1).
func BuildTable(spec TableSpec) (*Table, error) {
	if err := spec.Default.Validate(); err != nil {
		return nil, err
	}
	for i := range spec.Classes {
		if err := spec.Classes[i].Validate(); err != nil {
			return nil, err
		}
	}
	// configs[0] is the default, configs[1+i] is class i, then inline series configs.
	configs := make([]SeriesConfig, 0, 1+len(spec.Classes)+len(spec.Series))
	configs = append(configs, spec.Default)
	configs = append(configs, spec.Classes...)

	seriesCfg := make(map[uint64]uint32, len(spec.Series))
	for _, se := range spec.Series {
		if _, dup := seriesCfg[se.ID]; dup {
			return nil, fmt.Errorf("series %d listed twice", se.ID)
		}
		var idx uint32
		if se.Entry.Config != nil {
			if err := se.Entry.Config.Validate(); err != nil {
				return nil, err
			}
			configs = append(configs, *se.Entry.Config)
			idx = uint32(len(configs) - 1)
		} else {
			if se.Entry.Class < 0 || se.Entry.Class >= len(spec.Classes) {
				return nil, fmt.Errorf("series %d refers to a class that does not exist", se.ID)
			}
			idx = uint32(1 + se.Entry.Class)
		}
		seriesCfg[se.ID] = idx
	}

	clusterOf := make(map[uint64]uint32, len(spec.Clusters))
	for _, c := range spec.Clusters {
		if _, dup := clusterOf[c.ID]; dup {
			return nil, fmt.Errorf("cluster entry %d listed twice", c.ID)
		}
		clusterOf[c.ID] = c.Cluster
	}
	// The representative of a cluster is the smallest member id (ADR 20, item 1).
	minOf := make(map[uint32]uint64)
	for _, c := range spec.Clusters {
		if m, ok := minOf[c.Cluster]; !ok || c.ID < m {
			minOf[c.Cluster] = c.ID
		}
	}

	cold := make(map[uint64]uint16, len(spec.ColdFlags))
	for _, cf := range spec.ColdFlags {
		if cf.Flags&^ColdMask != 0 {
			return nil, fmt.Errorf("series %d has cold flags outside the cold mask", cf.ID)
		}
		cold[cf.ID] = cf.Flags
	}

	rep := func(k uint64) uint64 {
		if c, ok := clusterOf[k]; ok {
			return minOf[c]
		}
		return k
	}

	keys := make([]uint64, 0, len(spec.Series)+len(spec.Clusters)+len(spec.ColdFlags))
	for _, se := range spec.Series {
		keys = append(keys, se.ID)
	}
	for _, c := range spec.Clusters {
		keys = append(keys, c.ID)
	}
	for _, cf := range spec.ColdFlags {
		keys = append(keys, cf.ID)
	}
	slices.Sort(keys)
	keys = slices.Compact(keys)

	index := make(map[uint64]Resolved, len(keys))
	for _, k := range keys {
		eff := rep(k)
		index[k] = Resolved{Eff: eff, Cfg: seriesCfg[eff], Cold: cold[eff]}
	}
	return &Table{
		Version:          spec.Version,
		ColdValidUntilNs: spec.ColdValidUntilNs,
		configs:          configs,
		index:            index,
	}, nil
}

// EmptyTable is the table in force before any publication: default config, no cold results.
func EmptyTable() *Table {
	t, err := BuildTable(TableSpec{Default: DefaultSeriesConfig()})
	if err != nil {
		panic(err) // the default table is valid
	}
	return t
}

// Lookup is one probe. Unmapped ids resolve to themselves with the default config.
func (t *Table) Lookup(id uint64) Resolved {
	if r, ok := t.index[id]; ok {
		return r
	}
	return Resolved{Eff: id}
}

// Config returns the configuration at an index from Resolved.Cfg.
func (t *Table) Config(idx uint32) SeriesConfig {
	return t.configs[idx]
}

// ColdValid reports whether cold results are valid at stream time now (SPEC 6).
func (t *Table) ColdValid(now int64) bool {
	return t.ColdValidUntilNs != nil && now <= *t.ColdValidUntilNs
}
