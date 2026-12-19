package core

import (
	"math"
	"math/bits"
)

// SketchCap is the capacity of a sketch in buckets (SPEC 5.6).
const SketchCap = 8

// Sketch is a fixed-capacity, mergeable bucket sketch (SPEC 5.6, ADR 5). Buckets are keyed on
// the top 16 bits of the binary64 pattern: sign, exponent and four mantissa bits. The zero value
// is the empty sketch. It holds no heap memory.
type Sketch struct {
	n      uint8
	keys   [SketchCap]uint16
	counts [SketchCap]uint64
}

// KeyOf is the bucket key of a value.
func KeyOf(v float64) uint16 {
	return uint16(math.Float64bits(v) >> 48)
}

// ValueOf is the representative of a bucket: the midpoint of its interval. Zeros and subnormals
// (exponent field 0) are represented as zero.
func ValueOf(key uint16) float64 {
	exponent := (key >> 4) & 0x7FF
	negative := key&0x8000 != 0
	if exponent == 0 {
		if negative {
			return math.Copysign(0, -1)
		}
		return 0
	}
	return math.Float64frombits(uint64(key)<<48 | 1<<47)
}

// Insert records one value. Non-finite values are ignored (SPEC 5.3).
func (s *Sketch) Insert(v float64) {
	if !math.IsNaN(v) && !math.IsInf(v, 0) {
		s.addKey(KeyOf(v), 1)
	}
}

// Merge adds the buckets of other to s, one by one, with the collapse rule.
func (s *Sketch) Merge(other *Sketch) {
	for i := 0; i < int(other.n); i++ {
		s.addKey(other.keys[i], other.counts[i])
	}
}

// Count is the total count of all buckets.
func (s *Sketch) Count() uint64 {
	var t uint64
	for i := 0; i < int(s.n); i++ {
		t = satAddU64(t, s.counts[i])
	}
	return t
}

// Len is the number of buckets in use.
func (s *Sketch) Len() int { return int(s.n) }

// Bucket is one (key, count) pair.
type Bucket struct {
	Key   uint16
	Count uint64
}

// Buckets returns the buckets sorted by key.
func (s *Sketch) Buckets() []Bucket {
	out := make([]Bucket, s.n)
	for i := range out {
		out[i] = Bucket{s.keys[i], s.counts[i]}
	}
	return out
}

// Quantile is the q-quantile by nearest rank over the representatives, or ok=false when empty.
func (s *Sketch) Quantile(q float64) (float64, bool) {
	total := s.Count()
	if total == 0 {
		return 0, false
	}
	if math.IsNaN(q) {
		q = 0
	}
	q = math.Max(0, math.Min(1, q))
	rank := uint64(math.Ceil(q * float64(total)))
	if rank < 1 {
		rank = 1
	}
	if rank > total {
		rank = total
	}
	type vc struct {
		v float64
		c uint64
	}
	order := make([]vc, s.n)
	for i := range order {
		order[i] = vc{ValueOf(s.keys[i]), s.counts[i]}
	}
	// total_cmp order: -0 sorts before +0.
	sortSlice(order, func(a, b vc) bool {
		if a.v != b.v {
			return a.v < b.v
		}
		return math.Signbit(a.v) && !math.Signbit(b.v)
	})
	var cum uint64
	for _, e := range order {
		cum = satAddU64(cum, e.c)
		if cum >= rank {
			return e.v, true
		}
	}
	return order[len(order)-1].v, true
}

func (s *Sketch) addKey(key uint16, count uint64) {
	n := int(s.n)
	// Binary search for key among the sorted keys.
	lo, hi := 0, n
	for lo < hi {
		mid := (lo + hi) / 2
		if s.keys[mid] < key {
			lo = mid + 1
		} else {
			hi = mid
		}
	}
	if lo < n && s.keys[lo] == key {
		s.counts[lo] = satAddU64(s.counts[lo], count)
		return
	}
	pos := lo
	if n < SketchCap {
		copy(s.keys[pos+1:n+1], s.keys[pos:n])
		copy(s.counts[pos+1:n+1], s.counts[pos:n])
		s.keys[pos] = key
		s.counts[pos] = count
		s.n++
		return
	}
	// Full: collapse into the nearest existing bucket by key (SPEC 5.6).
	best := 0
	bestD := uint32(math.MaxUint32)
	for i := 0; i < n; i++ {
		d := uint32(absInt(int(s.keys[i]) - int(key)))
		if d < bestD {
			bestD = d
			best = i
		}
	}
	s.counts[best] = satAddU64(s.counts[best], count)
}

func satAddU64(a, b uint64) uint64 {
	s, carry := bits.Add64(a, b, 0)
	if carry != 0 {
		return math.MaxUint64
	}
	return s
}

func absInt(x int) int {
	if x < 0 {
		return -x
	}
	return x
}
