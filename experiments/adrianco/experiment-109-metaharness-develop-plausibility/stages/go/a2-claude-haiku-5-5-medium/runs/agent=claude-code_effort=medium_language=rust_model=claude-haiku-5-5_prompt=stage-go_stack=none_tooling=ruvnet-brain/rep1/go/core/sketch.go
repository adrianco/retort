package plausibility

import "math"

// SketchSlots is the fixed capacity of a sketch (SPEC.md 5.4).
const SketchSlots = 16

// Sketch is the fixed-capacity, bit-indexed quantile sketch (ADR 5, SPEC.md 5.4).
// Keys are derived from IEEE bits, so no logarithm is needed. The zero value is empty.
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
	mag := bits &^ (1 << 63)
	if mag == 0 {
		return 0, true
	}
	exp := int32((mag >> 52) & 0x7FF)
	top := int32((mag >> 47) & 0x1F)
	k := ((exp << 5) | top) + 1
	if bits>>63 == 1 {
		k = -k
	}
	return k, true
}

// Add records one value. Values without a key (NaN, infinities) are ignored.
// When the sketch is full and the key is new, the count goes to the slot whose key
// is numerically closest, ties to the lowest index.
func (s *Sketch) Add(v float64) {
	k, ok := SketchKey(v)
	if !ok {
		return
	}
	n := int(s.Len)
	for i := 0; i < n; i++ {
		if s.Keys[i] == k {
			s.Counts[i] = satAddU32(s.Counts[i], 1)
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
	s.Counts[best] = satAddU32(s.Counts[best], 1)
}

// Total is the sum of all bucket counts.
func (s *Sketch) Total() uint64 {
	var t uint64
	for i := 0; i < int(s.Len); i++ {
		t += uint64(s.Counts[i])
	}
	return t
}
