// Package core is the native Go port of the Plausibility hot path (ADR 3). It mirrors
// crates/plausibility-core: same verdict layout, flags, penalties, ladder, table and sketch,
// with no cgo and no dependencies outside the standard library. SPEC.md is the specification.
package core

import "encoding/binary"

// FormatVersion is written into every verdict (SPEC 1).
const FormatVersion uint8 = 1

// Flag bits. Bit h-1 is hazard h of DESIGN.md (SPEC 2).
const (
	FlagMissing      uint16 = 1 << 0
	FlagZeroed       uint16 = 1 << 1
	FlagOverflow     uint16 = 1 << 2
	FlagCorrupt      uint16 = 1 << 3
	FlagOutOfOrder   uint16 = 1 << 4
	FlagTooRapid     uint16 = 1 << 5
	FlagInfrequent   uint16 = 1 << 6
	FlagDelayed      uint16 = 1 << 7
	FlagCoordination uint16 = 1 << 8
	FlagDegradation  uint16 = 1 << 9
	FlagUnchecked    uint16 = 1 << 10
	FlagSummarised   uint16 = 1 << 11
)

// ColdMask are the bits set by the cold path (SPEC 2).
const ColdMask = FlagZeroed | FlagCorrupt | FlagCoordination | FlagDegradation

// AnnotateMask are the bits that make a passing sample an annotate rather than a pass.
const AnnotateMask uint16 = 0x07FF

// Action codes (SPEC 1).
const (
	ActionPass      uint8 = 0
	ActionAnnotate  uint8 = 1
	ActionDedup     uint8 = 2
	ActionSummarise uint8 = 3
	ActionSample    uint8 = 4
)

// penalty per flag bit, in bit order (SPEC 3).
var penalty = [12]uint32{255, 200, 200, 150, 60, 30, 40, 60, 100, 80, 100, 0}

// Confidence is 255 minus the saturating sum of the penalties of the set flags.
func Confidence(flags uint16) uint8 {
	var p uint32
	for bit, v := range penalty {
		if flags&(1<<bit) != 0 {
			p += v
		}
	}
	if p >= 255 {
		return 0
	}
	return uint8(255 - p)
}

// Verdict is the 16-byte verdict (ADR 2, SPEC 1).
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

// Bytes encodes the verdict as the 16-byte little-endian wire record.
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

// VerdictFromBytes decodes the 16-byte wire record.
func VerdictFromBytes(b [16]byte) Verdict {
	return Verdict{
		Confidence:       b[0],
		Action:           b[1],
		Flags:            binary.LittleEndian.Uint16(b[2:4]),
		Suppressed:       binary.LittleEndian.Uint32(b[4:8]),
		LagMs:            binary.LittleEndian.Uint32(b[8:12]),
		FormatVersion:    b[12],
		Rung:             b[13],
		ThresholdVersion: binary.LittleEndian.Uint16(b[14:16]),
	}
}
