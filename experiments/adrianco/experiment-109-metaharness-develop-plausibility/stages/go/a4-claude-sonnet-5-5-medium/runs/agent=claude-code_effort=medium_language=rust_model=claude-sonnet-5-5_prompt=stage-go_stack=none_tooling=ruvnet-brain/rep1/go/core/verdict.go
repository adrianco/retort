// Package core is the native Go port of the Plausibility hot path (ADR 3).
// It follows SPEC.md exactly and has no dependencies beyond the standard library.
package core

import (
	"encoding/binary"
	"errors"
)

// Flag bits (SPEC.md section 1).
const (
	FlagMissing     uint16 = 1 << 0
	FlagZeroed      uint16 = 1 << 1
	FlagOverflow    uint16 = 1 << 2
	FlagCorrupted   uint16 = 1 << 3
	FlagOutOfOrder  uint16 = 1 << 4
	FlagTooRapid    uint16 = 1 << 5
	FlagInfrequent  uint16 = 1 << 6
	FlagDelayed     uint16 = 1 << 7
	FlagCoordinate  uint16 = 1 << 8
	FlagDegradation uint16 = 1 << 9
	FlagUnchecked   uint16 = 1 << 10
	FlagSummarised  uint16 = 1 << 11

	FlagReservedMask uint16 = 0xF000
)

// FlagNames is indexed by bit.
var FlagNames = [12]string{"missing", "zeroed", "overflow", "corrupted", "out_of_order",
	"too_rapid", "infrequent", "delayed", "coordination", "degradation", "unchecked", "summarised"}

// FormatVersion is the verdict format version.
const FormatVersion uint8 = 1

// DefaultPenalties is the default confidence penalty table (SPEC.md 2.3).
var DefaultPenalties = [12]uint8{255, 128, 192, 192, 96, 32, 64, 64, 64, 64, 32, 0}

// Action is the verdict action.
type Action uint8

const (
	ActionPass Action = iota
	ActionAnnotate
	ActionDedup
	ActionSummarise
	ActionSample
)

var actionNames = [5]string{"pass", "annotate", "dedup", "summarise", "sample"}

func (a Action) String() string {
	if int(a) < len(actionNames) {
		return actionNames[a]
	}
	return "invalid"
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

// Rung is a spike-ladder rung.
type Rung uint8

const (
	RungPass Rung = iota
	RungDedup
	RungSummarise
	RungSample
)

var rungNames = [4]string{"pass", "dedup", "summarise", "sample"}

func (r Rung) String() string {
	if int(r) < len(rungNames) {
		return rungNames[r]
	}
	return "invalid"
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

// Verdict is the 16-byte confidence verdict (SPEC.md 2).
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

// VerdictSize is the wire size of a verdict.
const VerdictSize = 16

// ComputeConfidence is 255 minus the penalties of every set flag, saturating at 0.
func ComputeConfidence(f uint16, pen *[12]uint8) uint8 {
	c := uint8(255)
	for b := 0; b < 12; b++ {
		if f&(1<<uint(b)) != 0 {
			p := pen[b]
			if p >= c {
				c = 0
			} else {
				c -= p
			}
		}
	}
	return c
}

// Bytes encodes the verdict little-endian.
func (v Verdict) Bytes() [VerdictSize]byte {
	var b [VerdictSize]byte
	b[0] = v.Confidence
	b[1] = byte(v.Action)
	binary.LittleEndian.PutUint16(b[2:], v.Flags)
	binary.LittleEndian.PutUint32(b[4:], v.Suppressed)
	binary.LittleEndian.PutUint32(b[8:], v.LagMs)
	b[12] = v.FormatVersion
	b[13] = byte(v.Rung)
	binary.LittleEndian.PutUint16(b[14:], v.ThresholdVersion)
	return b
}

// ErrDecode is returned for invalid verdict bytes.
var ErrDecode = errors.New("invalid verdict")

// VerdictFromBytes decodes and validates a verdict.
func VerdictFromBytes(b [VerdictSize]byte) (Verdict, error) {
	v := Verdict{
		Confidence:       b[0],
		Action:           Action(b[1]),
		Flags:            binary.LittleEndian.Uint16(b[2:]),
		Suppressed:       binary.LittleEndian.Uint32(b[4:]),
		LagMs:            binary.LittleEndian.Uint32(b[8:]),
		FormatVersion:    b[12],
		Rung:             Rung(b[13]),
		ThresholdVersion: binary.LittleEndian.Uint16(b[14:]),
	}
	if v.FormatVersion != FormatVersion || v.Flags&FlagReservedMask != 0 || v.Action > ActionSample || v.Rung > RungSample {
		return Verdict{}, ErrDecode
	}
	return v, nil
}
