// Package core is the native Go port of the Plausibility hot path (SPEC.md sections 2-6).
// It has no dependencies beyond the standard library and no cgo. It must produce verdicts
// identical to the Rust reference `plausibility-core` on the same input (ADR 4).
package core

import (
	"encoding/binary"
	"errors"
)

// Flag bits; bit i (0..9) is hazard i+1.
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
	ReservedMask    uint16 = 0xF000
)

// FlagNames is indexed by bit number.
var FlagNames = [12]string{"missing", "zeroed", "overflowed", "corrupted", "out_of_order",
	"too_rapid", "infrequent", "delayed", "coordination", "degradation", "unchecked", "summarised"}

const FormatVersion = 1

// DefaultPenalties is SPEC.md 2.3.
var DefaultPenalties = [12]uint8{255, 128, 192, 192, 96, 32, 64, 64, 64, 64, 32, 0}

// Confidence is 255 minus the saturating sum of the penalties of the set flags, in bit order.
func Confidence(f uint16, p *[12]uint8) uint8 {
	c := uint8(255)
	for i := 0; i < 12; i++ {
		if f&(1<<i) != 0 {
			if c < p[i] {
				c = 0
			} else {
				c -= p[i]
			}
		}
	}
	return c
}

type Action uint8

const (
	ActionPass Action = iota
	ActionAnnotate
	ActionDedup
	ActionSummarise
	ActionSample
)

var actionNames = [5]string{"pass", "annotate", "dedup", "summarise", "sample"}

func (a Action) String() string { return actionNames[a] }

type Rung uint8

const (
	RungPass Rung = iota
	RungDedup
	RungSummarise
	RungSample
)

var rungNames = [4]string{"pass", "dedup", "summarise", "sample"}

func (r Rung) String() string { return rungNames[r] }

func ActionFromName(s string) (Action, bool) {
	for i, n := range actionNames {
		if n == s {
			return Action(i), true
		}
	}
	return 0, false
}

func RungFromName(s string) (Rung, bool) {
	for i, n := range rungNames {
		if n == s {
			return Rung(i), true
		}
	}
	return 0, false
}

// Verdict is the 16-byte verdict record (SPEC.md 2.1).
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

// Bytes encodes the verdict little-endian.
func (v Verdict) Bytes() [16]byte {
	var b [16]byte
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

var ErrBadVerdict = errors.New("invalid verdict record")

// VerdictFromBytes decodes and validates a verdict (SPEC.md 2.1).
func VerdictFromBytes(b [16]byte) (Verdict, error) {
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
	if v.FormatVersion != FormatVersion || v.Flags&ReservedMask != 0 || v.Action > ActionSample || v.Rung > RungSample {
		return Verdict{}, ErrBadVerdict
	}
	return v, nil
}
