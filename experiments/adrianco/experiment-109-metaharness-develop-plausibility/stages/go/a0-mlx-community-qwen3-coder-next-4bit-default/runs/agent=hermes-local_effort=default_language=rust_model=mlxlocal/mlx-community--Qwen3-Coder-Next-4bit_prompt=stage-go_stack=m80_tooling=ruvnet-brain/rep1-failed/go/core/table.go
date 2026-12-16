// Copyright 2026 Plausibility Authors
// SPDX-License-Identifier: Apache-2.0

// Package table implements threshold tables (SPEC.md section 4).
package core

import (
	"fmt"
	"math"
)

// Kind represents the metric kind.
type Kind uint8

const (
	KindGauge   Kind = 0
	KindCounter Kind = 1
)

func (k Kind) Name() string {
	switch k {
	case KindGauge:
		return "gauge"
	case KindCounter:
		return "counter"
	default:
		return fmt.Sprintf("unknown(%d)", k)
	}
}

func KindFromName(s string) Kind {
	switch s {
	case "gauge":
		return KindGauge
	case "counter":
		return KindCounter
	default:
		return KindGauge
	}
}

// SeriesConfig holds per-series thresholds.
type SeriesConfig struct {
	Kind              Kind
	ExpectedIntervalNs int64
	Min               float64
	Max               float64
	MaxStep           float64
	MaxLagNs          int64
	MaxSkewNs         int64
	Budget            uint32
}

func DefaultSeriesConfig() SeriesConfig {
	return SeriesConfig{
		Kind:               KindGauge,
		ExpectedIntervalNs: 10_000_000_000, // 10 seconds
		Min:                float64Neginf(),
		Max:                float64Inf(),
		MaxStep:            float64Inf(),
		MaxLagNs:           2_000_000_000, // 2 seconds
		MaxSkewNs:          1_000_000_000, // 1 second
		Budget:             0,
	}
}

// ColdMode represents cold path mode.
type ColdMode uint8

const (
	ColdModeDisabled ColdMode = 0
	ColdModeRequired ColdMode = 1
)

// ThresholdTable is the immutable table the cold path publishes.
type ThresholdTable struct {
	Version           uint16
	WindowNs          int64
	GlobalBudget      uint32
	SampleKeep        uint32
	MissingFactor     int64
	InfrequentFactor  int64
	ColdMode          ColdMode
	ColdValidUntilNs  int64
	Penalties         [12]uint8
	DefaultSeries     SeriesConfig
}

func DefaultThresholdTable() ThresholdTable {
	return ThresholdTable{
		Version:          1,
		WindowNs:         1_000_000_000, // 1 second
		GlobalBudget:     100_000,
		SampleKeep:       10,
		MissingFactor:    3,
		InfrequentFactor: 2,
		ColdMode:         ColdModeDisabled,
		ColdValidUntilNs: int64Min(),
		Penalties:        DefaultPenalties,
		DefaultSeries:    DefaultSeriesConfig(),
	}
}

// Effective budget for a series (SPEC 4.2).
func (t *ThresholdTable) Budget(c *SeriesConfig) uint32 {
	if c.Budget > 0 {
		return c.Budget
	}
	iv := c.ExpectedIntervalNs
	if iv <= 0 {
		iv = 1
	}
	b := (t.WindowNs / iv) * 2
	if b < 4 {
		return 4
	}
	if b > uint64Max() {
		return uint32Max()
	}
	return uint32(b)
}

// Helper functions for float64 constants.
func float64Inf() float64 { return 1.0 / 0.0 }
func float64Neginf() float64 { return -1.0 / 0.0 }

// Helper functions for uint64 constants.
func uint64Max() uint64 { return 1<<64 - 1 }
func uint32Max() uint32 { return 1<<32 - 1 }
func int64Min() int64 { return math.MinInt64 }
