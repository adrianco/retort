// Copyright 2026 Plausibility Authors
// SPDX-License-Identifier: Apache-2.0

// Package core is the dependency-free reference hot path (ADRs 2, 5, 6, 7).
package core

// SeriesID computes the 64-bit FNV-1a hash of a series name (SPEC.md 3.1).
func SeriesID(name string) uint64 {
	h := uint64(0xcbf29ce484222325)
	for i := 0; i < len(name); i++ {
		h ^= uint64(name[i])
		h = h * 0x100000001b3
	}
	return h
}
