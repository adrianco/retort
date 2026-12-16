package core

import (
	"math"
)

// SketchSlots is the fixed bucket capacity (SPEC.md 5.4).
const SketchSlots = 16

// Sketch is a fixed-capacity, bit-indexed quantile sketch (ADR 5). Unused slots are zero.
type Sketch struct {
	Len    uint8
	Keys   [SketchSlots]int32
	Counts [SketchSlots]uint32
}

// SketchKey returns the bucket key of v, or false for NaN and infinities.
func SketchKey(v float64) (int32, bool) {
	if math.IsNaN(v) || math.IsInf(v, 0) {
		return 0, false
	}
	bits := math.Float64bits(v)
	mag := bits & 0x7FFF_FFFF_FFFF_FFFF
	if mag == 0 {
		return 0, true
	}
	exp := int32((mag >> 52) & 0x7FF)
	top := int32((mag >> 47) & 0x1F)
	k := ((exp << 5) | top) + 1
	if bits>>63 == 1 {
		return -k, true
	}
	return k, true
}

// Add records one value (SPEC.md 5.4).
func (s *Sketch) Add(v float64) {
	k, ok := SketchKey(v)
	if !ok {
		return
	}
	n := int(s.Len)
	for i := 0; i < n; i++ {
		if s.Keys[i] == k {
			if s.Counts[i] != math.MaxUint32 {
				s.Counts[i]++
			}
			return
		}
	}
	if n < SketchSlots {
		s.Keys[n] = k
		s.Counts[n] = 1
		s.Len++
		return
	}
	best := 0
	var bestD int64 = math.MaxInt64
	for i := 0; i < n; i++ {
		d := int64(s.Keys[i]) - int64(k)
		if d < 0 {
			d = -d
		}
		if d < bestD {
			bestD = d
			best = i
		}
	}
	if s.Counts[best] != math.MaxUint32 {
		s.Counts[best]++
	}
}

// Total is the sum of all bucket counts.
func (s *Sketch) Total() uint64 {
	var t uint64
	for i := 0; i < int(s.Len); i++ {
		t += uint64(s.Counts[i])
	}
	return t
}
