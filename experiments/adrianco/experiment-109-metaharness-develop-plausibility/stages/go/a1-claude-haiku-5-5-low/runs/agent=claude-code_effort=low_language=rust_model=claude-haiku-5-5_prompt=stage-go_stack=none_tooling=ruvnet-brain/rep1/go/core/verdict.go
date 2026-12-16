// Package core is the native Go port of the Rust reference hot path
// `plausibility-core` (SPEC.md sections 1-6). It has no dependencies outside the
// standard library and no cgo. Verdicts must be identical to the Rust core on the
// same input; the golden corpus test checks this.
package core

import (
	"encoding/binary"
	"errors"
)

// Flag bits. Bit i (0..=9) is hazard i+1 (SPEC.md section 1).
const (
	FlagMissing      uint16 = 1 << 0  // hazard 1
	FlagZeroed       uint16 = 1 << 1  // hazard 2 (cold)
	FlagOverflow     uint16 = 1 << 2  // hazard 3
	FlagCorrupted    uint16 = 1 << 3  // hazard 4
	FlagOutOfOrder   uint16 = 1 << 4  // hazard 5
	FlagTooRapid     uint16 = 1 << 5  // hazard 6
	FlagInfrequent   uint16 = 1 << 6  // hazard 7
	FlagDelayed      uint16 = 1 << 7  // hazard 8
	FlagCoordination uint16 = 1 << 8  // hazard 9 (cold)
	FlagDegradation  uint16 = 1 << 9  // hazard 10 (cold)
	FlagUnchecked    uint16 = 1 << 10 //
	FlagSummarised   uint16 = 1 << 11 //
	// FlagReservedMask covers bits 12..15, which MUST be zero in format version 1.
	FlagReservedMask uint16 = 0xF000
)

// FlagNames are the canonical names, indexed by bit number.
var FlagNames = [12]string{
	"missing", "zeroed", "overflowed", "corrupted", "out_of_order", "too_rapid",
	"infrequent", "delayed", "coordination", "degradation", "unchecked", "summarised",
}

// FormatVersion is the wire format version (ADR 2).
const FormatVersion uint8 = 1

// VerdictSize is the wire record size in bytes.
const VerdictSize = 16

// DefaultPenalties are the confidence penalties indexed by flag bit (SPEC.md 2.3).
var DefaultPenalties = [12]uint8{255, 128, 192, 192, 96, 32, 64, 64, 64, 64, 32, 0}

// Action is the verdict action (SPEC.md 2.2).
type Action uint8

const (
	ActionPass Action = iota
	ActionAnnotate
	ActionDedup
	ActionSummarise
	ActionSample
)

var actionNames = [...]string{"pass", "annotate", "dedup", "summarise", "sample"}

// String returns the OTLP attribute value for the action.
func (a Action) String() string {
	if int(a) < len(actionNames) {
		return actionNames[a]
	}
	return "unknown"
}

// ActionFromName parses an action name.
func ActionFromName(s string) (Action, bool) {
	for i, n := range actionNames {
		if n == s {
			return Action(i), true
		}
	}
	return 0, false
}

// Rung is the spike-ladder rung (SPEC.md 2.2, ADR 6).
type Rung uint8

const (
	RungPass Rung = iota
	RungDedup
	RungSummarise
	RungSample
)

var rungNames = [...]string{"pass", "dedup", "summarise", "sample"}

// String returns the OTLP attribute value for the rung.
func (r Rung) String() string {
	if int(r) < len(rungNames) {
		return rungNames[r]
	}
	return "unknown"
}

// RungFromName parses a rung name.
func RungFromName(s string) (Rung, bool) {
	for i, n := range rungNames {
		if n == s {
			return Rung(i), true
		}
	}
	return 0, false
}

// Verdict is the 16-byte verdict (SPEC.md 2.1).
type Verdict struct {
	Confidence       uint8
	Action           Action
	Flags            uint16
	Suppressed       uint32
	LagMs            uint32
	FormatVersion    uint8
	Rung             Rung
	ThresholdVersion uint16
}

// Decode errors (SPEC.md 2.1: a decoder MUST reject these).
var (
	ErrUnknownVersion = errors.New("unknown format version")
	ErrReservedFlags  = errors.New("reserved flag bits set")
	ErrBadAction      = errors.New("action > 4")
	ErrBadRung        = errors.New("rung > 3")
)

// Confidence is 255 minus the saturating sum of the penalties of every set flag bit.
func Confidence(f uint16, penalties *[12]uint8) uint8 {
	c := uint8(255)
	for i := 0; i < 12; i++ {
		if f&(1<<i) != 0 {
			p := penalties[i]
			if c > p {
				c -= p
			} else {
				c = 0
			}
		}
	}
	return c
}

// Encode returns the little-endian 16-byte wire record.
func (v Verdict) Encode() [VerdictSize]byte {
	var b [VerdictSize]byte
	b[0] = v.Confidence
	b[1] = uint8(v.Action)
	binary.LittleEndian.PutUint16(b[2:4], v.Flags)
	binary.LittleEndian.PutUint32(b[4:8], v.Suppressed)
	binary.LittleEndian.PutUint32(b[8:12], v.LagMs)
	b[12] = v.FormatVersion
	b[13] = uint8(v.Rung)
	binary.LittleEndian.PutUint16(b[14:16], v.ThresholdVersion)
	return b
}

// DecodeVerdict parses a 16-byte wire record, rejecting anything SPEC.md 2.1 forbids.
func DecodeVerdict(b [VerdictSize]byte) (Verdict, error) {
	if b[12] != FormatVersion {
		return Verdict{}, ErrUnknownVersion
	}
	flags := binary.LittleEndian.Uint16(b[2:4])
	if flags&FlagReservedMask != 0 {
		return Verdict{}, ErrReservedFlags
	}
	if b[1] > uint8(ActionSample) {
		return Verdict{}, ErrBadAction
	}
	if b[13] > uint8(RungSample) {
		return Verdict{}, ErrBadRung
	}
	return Verdict{
		Confidence:       b[0],
		Action:           Action(b[1]),
		Flags:            flags,
		Suppressed:       binary.LittleEndian.Uint32(b[4:8]),
		LagMs:            binary.LittleEndian.Uint32(b[8:12]),
		FormatVersion:    b[12],
		Rung:             Rung(b[13]),
		ThresholdVersion: binary.LittleEndian.Uint16(b[14:16]),
	}, nil
}
