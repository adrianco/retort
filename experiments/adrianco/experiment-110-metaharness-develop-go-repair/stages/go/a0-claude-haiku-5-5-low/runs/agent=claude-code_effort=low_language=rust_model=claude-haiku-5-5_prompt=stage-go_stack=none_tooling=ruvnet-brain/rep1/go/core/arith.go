package core

import "math"

// Saturating i64 arithmetic, as Rust's saturating_* methods (SPEC.md, notation).

func satAdd(a, b int64) int64 {
	c := a + b
	if (b > 0 && c < a) || (b < 0 && c > a) {
		if b > 0 {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return c
}

func satSub(a, b int64) int64 {
	c := a - b
	if (b < 0 && c < a) || (b > 0 && c > a) {
		if b < 0 {
			return math.MaxInt64
		}
		return math.MinInt64
	}
	return c
}

func satMul(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	c := a * b
	if c/b != a || (a == -1 && b == math.MinInt64) || (b == -1 && a == math.MinInt64) {
		if (a < 0) != (b < 0) {
			return math.MinInt64
		}
		return math.MaxInt64
	}
	return c
}

// satNeg is Rust's saturating_neg: -MinInt64 saturates to MaxInt64.
func satNeg(a int64) int64 {
	if a == math.MinInt64 {
		return math.MaxInt64
	}
	return -a
}

// floorDiv is floor division for a positive divisor (Rust div_euclid).
func floorDiv(a, b int64) int64 {
	q := a / b
	if a%b < 0 {
		q--
	}
	return q
}

func satAddU32(a, b uint32) uint32 {
	if a > math.MaxUint32-b {
		return math.MaxUint32
	}
	return a + b
}

// lagMsOf is max(0, lag_ns) / 1 000 000, clamped to u32::MAX (SPEC.md 2.4).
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
