package core

import "math"

// SketchSlots is the sketch capacity (SPEC.md 5.4).
const SketchSlots = 16

// Sketch is the fixed-capacity bit-indexed quantile sketch (ADR 5).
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
	mag := bits & 0x7FFFFFFFFFFFFFFF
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

// BucketLower is the lower bound of a key's bucket (for display).
func BucketLower(k int32) float64 {
	if k == 0 {
		return 0
	}
	a := k
	if a < 0 {
		a = -a
	}
	v := math.Float64frombits(uint64(a-1) << 47)
	if k < 0 {
		return -v
	}
	return v
}

func satAdd32(a uint32) uint32 {
	if a == math.MaxUint32 {
		return a
	}
	return a + 1
}

// Add adds a value to the sketch.
func (s *Sketch) Add(v float64) {
	k, ok := SketchKey(v)
	if !ok {
		return
	}
	n := int(s.Len)
	for i := 0; i < n; i++ {
		if s.Keys[i] == k {
			s.Counts[i] = satAdd32(s.Counts[i])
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
	bestD := uint64(math.MaxUint64)
	for i := 0; i < n; i++ {
		d := int64(s.Keys[i]) - int64(k)
		if d < 0 {
			d = -d
		}
		if uint64(d) < bestD {
			bestD = uint64(d)
			best = i
		}
	}
	s.Counts[best] = satAdd32(s.Counts[best])
}

// Total is the number of values in the sketch.
func (s *Sketch) Total() uint64 {
	var t uint64
	for i := 0; i < int(s.Len); i++ {
		t += uint64(s.Counts[i])
	}
	return t
}
