// Package core is the native Go port of the plausibility hot path (ADR 3).
//
// It is a line-for-line port of the Rust reference `plausibility-core` and must
// produce identical records on the same input (SPEC.md, ADR 4). It depends only on
// the Go standard library and uses no cgo (ADR 10). Filter.Observe, Filter.Tick and
// Filter.Flush do not allocate.
package core

import (
	"encoding/binary"
	"errors"
)

// Flag bits. Bit i (0..9) is hazard i+1 (SPEC.md section 1).
const (
	FlagMissing      uint16 = 1 << 0 // hazard 1
	FlagZeroed       uint16 = 1 << 1 // hazard 2 (cold)
	FlagOverflow     uint16 = 1 << 2 // hazard 3
	FlagCorrupted    uint16 = 1 << 3 // hazard 4
	FlagOutOfOrder   uint16 = 1 << 4 // hazard 5
	FlagTooRapid     uint16 = 1 << 5 // hazard 6
	FlagInfrequent   uint16 = 1 << 6 // hazard 7
	FlagDelayed      uint16 = 1 << 7 // hazard 8
	FlagCoordination uint16 = 1 << 8 // hazard 9 (cold)
	FlagDegradation  uint16 = 1 << 9 // hazard 10 (cold)
	FlagUnchecked    uint16 = 1 << 10
	FlagSummarised   uint16 = 1 << 11

	HazardMask   uint16 = 0x03FF
	ReservedMask uint16 = 0xF000
)

// FlagNames are the canonical flag names, indexed by bit number.
var FlagNames = [12]string{
	"missing", "zeroed", "overflowed", "corrupted", "out_of_order", "too_rapid",
	"infrequent", "delayed", "coordination", "degradation", "unchecked", "summarised",
}

// HazardFlag returns the flag bit of hazard number n (1..10).
func HazardFlag(n uint8) uint16 { return 1 << (n - 1) }

// FormatVersion is the verdict format version (SPEC.md 2.1).
const FormatVersion uint8 = 1

// DefaultPenalties are the confidence penalties indexed by flag bit (SPEC.md 2.3).
var DefaultPenalties = [12]uint8{255, 128, 192, 192, 96, 32, 64, 64, 64, 64, 32, 0}

// Confidence is 255 minus the saturating sum of the penalties of every set flag.
func Confidence(f uint16, p *[12]uint8) uint8 {
	c := uint8(255)
	for i := 0; i < 12; i++ {
		if f&(1<<i) != 0 {
			if p[i] >= c {
				c = 0
			} else {
				c -= p[i]
			}
		}
	}
	return c
}

// Action taken on a record (SPEC.md 2.2).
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

// Rung of the spike ladder (ADR 6).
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

// Verdict is the 16-byte verdict (ADR 2). Field order matches the wire order.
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

// VerdictSize is the size of the wire record in bytes.
const VerdictSize = 16

// Decode errors.
var (
	ErrBadAction      = errors.New("verdict: bad action")
	ErrBadRung        = errors.New("verdict: bad rung")
	ErrReservedFlags  = errors.New("verdict: reserved flag bits set")
	ErrUnknownVersion = errors.New("verdict: unknown format version")
)

// Bytes encodes the verdict as the 16-byte little-endian wire record.
func (v Verdict) Bytes() [16]byte {
	var b [16]byte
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

// DecodeVerdict decodes and validates a 16-byte wire record (SPEC.md 2.1).
func DecodeVerdict(b [16]byte) (Verdict, error) {
	if b[12] != FormatVersion {
		return Verdict{}, ErrUnknownVersion
	}
	flags := binary.LittleEndian.Uint16(b[2:4])
	if flags&ReservedMask != 0 {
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

// SeriesID is the 64-bit FNV-1a of a series name (SPEC.md 3.1).
func SeriesID(name string) uint64 {
	h := uint64(0xcbf29ce484222325)
	for i := 0; i < len(name); i++ {
		h ^= uint64(name[i])
		h *= 0x100000001b3
	}
	return h
}
