// Integer-arithmetic helpers mirroring Rust's saturating / wrapping /
// euclidean-division semantics exactly (SPEC.md §2, ADR 5). The hot path is
// integer-only; every saturating operation in the Rust reference has an
// explicit counterpart here so both implementations agree bit-for-bit.
//
// Wrapping arithmetic needs no helper: Go's two's-complement integer
// overflow wraps exactly like Rust's wrapping_add / wrapping_sub /
// wrapping_mul.

package core

import "math"

// satAddI mirrors i64::saturating_add.
func satAddI(a, b int64) int64 {
	r := a + b
	if a > 0 && b > 0 && r < 0 {
		return math.MaxInt64
	}
	if a < 0 && b < 0 && r > 0 {
		return math.MinInt64
	}
	return r
}

// satSubI mirrors i64::saturating_sub.
func satSubI(a, b int64) int64 {
	r := a - b
	if a > 0 && b < 0 && r < 0 {
		return math.MaxInt64
	}
	if a < 0 && b > 0 && r > 0 {
		return math.MinInt64
	}
	return r
}

// satMulI mirrors i64::saturating_mul.
func satMulI(a, b int64) int64 {
	if a == 0 || b == 0 {
		return 0
	}
	if a == -1 {
		return satSubI(0, b)
	}
	r := a * b
	if r/a != b {
		if (a < 0) != (b < 0) {
			return math.MinInt64
		}
		return math.MaxInt64
	}
	return r
}

// satAddU mirrors u64::saturating_add.
func satAddU(a, b uint64) uint64 {
	r := a + b
	if r < a {
		return math.MaxUint64
	}
	return r
}

// satSubU mirrors u64::saturating_sub.
func satSubU(a, b uint64) uint64 {
	if a < b {
		return 0
	}
	return a - b
}

// satMulU mirrors u64::saturating_mul.
func satMulU(a, b uint64) uint64 {
	if a == 0 || b == 0 {
		return 0
	}
	if a > math.MaxUint64/b {
		return math.MaxUint64
	}
	return a * b
}

// satAddU32 mirrors u32::saturating_add.
func satAddU32(a, b uint32) uint32 {
	r := a + b
	if r < a {
		return math.MaxUint32
	}
	return r
}

// satSubU32 mirrors u32::saturating_sub.
func satSubU32(a, b uint32) uint32 {
	if a < b {
		return 0
	}
	return a - b
}

// satSubU8 mirrors u8::saturating_sub.
func satSubU8(a, b uint8) uint8 {
	if a < b {
		return 0
	}
	return a - b
}

// minU64 mirrors u64::min.
func minU64(a, b uint64) uint64 {
	if a < b {
		return a
	}
	return b
}

// maxU32 mirrors u32::max.
func maxU32(a, b uint32) uint32 {
	if a > b {
		return a
	}
	return b
}

// divEuclid mirrors i64::div_euclid (the Rust hot path uses it for the window
// index: arrival_time_ns.div_euclid(window_ns)). Go's / truncates toward
// zero, so a negative dividend needs the floor adjustment.
func divEuclid(a, b int64) int64 {
	q := a / b
	if a%b != 0 && ((a < 0) != (b < 0)) {
		q--
	}
	return q
}

// asI64 clamps a u64 to i64::MAX, mirroring Rust's
// `x.min(i64::MAX as u64) as i64`.
func asI64(x uint64) int64 {
	if x > math.MaxInt64 {
		return math.MaxInt64
	}
	return int64(x)
}
