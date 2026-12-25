package core

import (
	"math"
	"sort"
)

const SketchBuckets = 16

type Sketch struct {
	len    uint8
	keys   [SketchBuckets]uint16
	counts [SketchBuckets]uint64
}

func NewSketch() Sketch { return Sketch{} }

func (s Sketch) KeyOf(v float64) uint16 { return SketchKeyOf(v) }

func SketchKeyOf(v float64) uint16 {
	bits := math.Float64bits(v)
	sign := uint16(bits >> 63)
	exp := uint16((bits >> 52) & 0x7ff)
	mant := uint16((bits >> 48) & 0xf)
	if exp == 0 {
		return sign << 15
	}
	return (sign << 15) | (exp << 4) | mant
}

func SketchBucketValue(key uint16) float64 {
	sign := uint64(key >> 15)
	exp := uint64((key >> 4) & 0x7ff)
	mant := uint64(key & 0xf)
	if exp == 0 {
		if sign == 1 {
			return math.Copysign(0, -1)
		}
		return 0
	}
	return math.Float64frombits((sign << 63) | (exp << 52) | (mant << 48) | (1 << 47))
}

func (s *Sketch) Add(v float64, count uint64) {
	if math.IsNaN(v) || math.IsInf(v, 0) {
		return
	}
	key := SketchKeyOf(v)
	n := int(s.len)
	for i := 0; i < n; i++ {
		if s.keys[i] == key {
			s.counts[i] = satAddU64(s.counts[i], count)
			return
		}
	}
	if n < SketchBuckets {
		pos := n
		for pos > 0 && s.keys[pos-1] > key {
			s.keys[pos] = s.keys[pos-1]
			s.counts[pos] = s.counts[pos-1]
			pos--
		}
		s.keys[pos] = key
		s.counts[pos] = count
		s.len++
		return
	}
	if key < s.keys[0] {
		s.counts[0] = satAddU64(s.counts[0], count)
		return
	}
	merged := s.counts[0]
	s.counts[1] = satAddU64(s.counts[1], merged)
	for i := 0; i < SketchBuckets-1; i++ {
		s.keys[i] = s.keys[i+1]
		s.counts[i] = s.counts[i+1]
	}
	s.len--
	s.Add(v, count)
}

func (s Sketch) Len() int      { return int(s.len) }
func (s Sketch) IsEmpty() bool { return s.len == 0 }

type Bucket struct {
	Key   uint16
	Count uint64
}

func (s Sketch) Buckets() []Bucket {
	out := make([]Bucket, 0, s.len)
	for i := 0; i < int(s.len); i++ {
		out = append(out, Bucket{Key: s.keys[i], Count: s.counts[i]})
	}
	return out
}

func (s Sketch) Total() uint64 {
	var total uint64
	for _, b := range s.Buckets() {
		total = satAddU64(total, b.Count)
	}
	return total
}

func (s Sketch) Quantile(q float64) (float64, bool) {
	total := s.Total()
	if total == 0 {
		return 0, false
	}
	if math.IsNaN(q) {
		q = 0
	} else if q < 0 {
		q = 0
	} else if q > 1 {
		q = 1
	}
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
	var ordered []vc
	for _, b := range s.Buckets() {
		ordered = append(ordered, vc{SketchBucketValue(b.Key), b.Count})
	}
	sort.SliceStable(ordered, func(i, j int) bool { return ordered[i].v < ordered[j].v })
	var seen uint64
	for _, e := range ordered {
		seen = satAddU64(seen, e.c)
		if seen >= rank {
			return e.v, true
		}
	}
	return 0, false
}

func satAddU64(a, b uint64) uint64 {
	if a > math.MaxUint64-b {
		return math.MaxUint64
	}
	return a + b
}
func satAddU32(a, b uint32) uint32 {
	if a > math.MaxUint32-b {
		return math.MaxUint32
	}
	return a + b
}
func satAddI64(a, b int64) int64 {
	if (b > 0 && a > math.MaxInt64-b) || (b < 0 && a < math.MinInt64-b) {
		if b > 0 {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return a + b
}
func satSubI64(a, b int64) int64 {
	if (b < 0 && a > math.MaxInt64+b) || (b > 0 && a < math.MinInt64+b) {
		if b < 0 {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return a - b
}
func satMulI64(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	// Use float-free overflow check via division.
	if a > 0 && b > 0 && a > math.MaxInt64/b {
		return math.MaxInt64
	}
	if a > 0 && b < 0 && b < math.MinInt64/a {
		return math.MinInt64
	}
	if a < 0 && b > 0 && a < math.MinInt64/b {
		return math.MinInt64
	}
	if a < 0 && b < 0 && a < math.MaxInt64/b {
		return math.MaxInt64
	}
	return a * b
}
func divEuclid(a, b int64) int64 {
	q := a / b
	r := a % b
	if r != 0 && ((r < 0) != (b < 0)) {
		q--
	}
	return q
}
