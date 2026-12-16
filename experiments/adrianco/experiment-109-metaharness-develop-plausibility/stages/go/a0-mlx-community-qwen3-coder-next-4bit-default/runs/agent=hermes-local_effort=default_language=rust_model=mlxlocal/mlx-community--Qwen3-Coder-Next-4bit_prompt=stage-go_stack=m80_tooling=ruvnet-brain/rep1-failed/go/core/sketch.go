// Copyright 2026 Plausibility Authors
// SPDX-License-Identifier: Apache-2.0

// Package sketch implements the DDSketch-like quantile sketch (SPEC.md section 5.4).
package core

import (
	"math"
)

// Sketch holds a compact representation of value distribution.
type Sketch struct {
	len    int
	keys   [16]uint64
	counts [16]uint32
}

// NewSketch creates a new empty sketch.
func NewSketch() *Sketch {
	return &Sketch{}
}

// Add inserts a value into the sketch.
func (s *Sketch) Add(v float64) {
	key := keyFromIEEE(v)
	if key == 0 && !math.IsNaN(v) && !math.IsInf(v, 0) {
		// key 0 is reserved for zero
		return
	}
	s.addKey(key)
}

func (s *Sketch) addKey(key uint64) {
	// Check if key already exists
	for i := 0; i < s.len; i++ {
		if s.keys[i] == key {
			s.counts[i]++
			return
		}
	}
	// Add to next free slot
	if s.len < 16 {
		s.keys[s.len] = key
		s.counts[s.len] = 1
		s.len++
		return
	}
	// Find slot with smallest |key - k|, ties to lowest index
	idx := 0
	minDiff := uint64Abs(s.keys[0] - key)
	for i := 1; i < 16; i++ {
		diff := uint64Abs(s.keys[i] - key)
		if diff < minDiff {
			minDiff = diff
			idx = i
		}
	}
	s.keys[idx] = key
	s.counts[idx]++
}

// KeyFromIEEE converts a float64 to a key (SPEC.md 5.4).
func KeyFromIEEE(v float64) uint64 {
	return keyFromIEEE(v)
}

func keyFromIEEE(v float64) uint64 {
	if v == 0 {
		return 0
	}
	if math.IsNaN(v) || math.IsInf(v, 0) {
		return 0
	}
	// Get IEEE 754 bits
	bits := math.Float64bits(v)
	sign := (bits >> 63) & 1
	biasedExp := (bits >> 52) & 0x7FF
	mantissa := bits & 0xFFFFFFFFFFFFF

	// k = (biased_exponent << 5 | top 5 mantissa bits) + 1, negated if v < 0
	key := uint64((biasedExp << 5) | (mantissa >> 47)) + 1
	if sign == 1 {
		key = ^key + 1 // negation in two's complement
	}
	return key
}

func uint64Abs(x uint64) uint64 {
	if x < 0 {
		return -x
	}
	return x
}

// Len returns the number of keys in the sketch.
func (s *Sketch) Len() int {
	return s.len
}

// Keys returns the keys array.
func (s *Sketch) Keys() [16]uint64 {
	return s.keys
}

// Counts returns the counts array.
func (s *Sketch) Counts() [16]uint32 {
	return s.counts
}

// Reset clears the sketch.
func (s *Sketch) Reset() {
	s.len = 0
	for i := 0; i < 16; i++ {
		s.keys[i] = 0
		s.counts[i] = 0
	}
}
