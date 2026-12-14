// Package core is the native Go port of plausibility-core (SPEC.md). It must
// produce records identical to the Rust reference on every corpus input.
package core

import "encoding/binary"

// FormatVersion is written into every verdict (SPEC section 1).
const FormatVersion uint8 = 1

// Flag bits (SPEC section 2).
const (
	FlagMissing       uint16 = 1 << 0
	FlagZeroed        uint16 = 1 << 1
	FlagOverflow      uint16 = 1 << 2
	FlagCorrupted     uint16 = 1 << 3
	FlagOutOfOrder    uint16 = 1 << 4
	FlagTooRapid      uint16 = 1 << 5
	FlagTooInfrequent uint16 = 1 << 6
	FlagDelayed       uint16 = 1 << 7
	FlagCoordination  uint16 = 1 << 8
	FlagDegradation   uint16 = 1 << 9
	FlagUnchecked     uint16 = 1 << 10
	FlagSummarised    uint16 = 1 << 11
	FlagHazardMask    uint16 = 0x03ff
)

// Action codes (SPEC section 1).
const (
	ActionPass      uint8 = 0
	ActionAnnotate  uint8 = 1
	ActionDedup     uint8 = 2
	ActionSummarise uint8 = 3
	ActionSample    uint8 = 4
)

// Verdict is the 16-byte record of SPEC section 1.
type Verdict struct {
	Confidence       uint8
	Action           uint8
	Flags            uint16
	Suppressed       uint32
	LagMs            uint32
	FormatVersion    uint8
	Rung             uint8
	ThresholdVersion uint16
}

// Bytes encodes the verdict as the little-endian wire record.
func (v Verdict) Bytes() [16]byte {
	var b [16]byte
	b[0] = v.Confidence
	b[1] = v.Action
	binary.LittleEndian.PutUint16(b[2:4], v.Flags)
	binary.LittleEndian.PutUint32(b[4:8], v.Suppressed)
	binary.LittleEndian.PutUint32(b[8:12], v.LagMs)
	b[12] = v.FormatVersion
	b[13] = v.Rung
	binary.LittleEndian.PutUint16(b[14:16], v.ThresholdVersion)
	return b
}

// penalty per flag bit 0..11 (SPEC section 3).
var penalty = [12]uint8{255, 200, 200, 255, 60, 40, 60, 80, 120, 120, 128, 0}

// Confidence computes the confidence of a set of flags (SPEC section 3).
func Confidence(flags uint16) uint8 {
	c := uint8(255)
	for bit := 0; bit < len(penalty); bit++ {
		if flags&(1<<bit) != 0 {
			if c > penalty[bit] {
				c -= penalty[bit]
			} else {
				c = 0
			}
		}
	}
	return c
}
