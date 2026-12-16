// Package core is the native Go port of the plausibility hot path (ADR 3).
// It mirrors the Rust reference crate plausibility-core exactly (SPEC.md); the
// golden corpus test in corpus_test.go checks that it does. No cgo, no dependencies.
package core

import "encoding/binary"

// Flag bits. Bit i (0..9) is hazard i+1 (SPEC.md section 1).
const (
	Missing      uint16 = 1 << 0
	Zeroed       uint16 = 1 << 1
	Overflow     uint16 = 1 << 2
	Corrupted    uint16 = 1 << 3
	OutOfOrder   uint16 = 1 << 4
	TooRapid     uint16 = 1 << 5
	Infrequent   uint16 = 1 << 6
	Delayed      uint16 = 1 << 7
	Coordination uint16 = 1 << 8
	Degradation  uint16 = 1 << 9
	Unchecked    uint16 = 1 << 10
	Summarised   uint16 = 1 << 11
	HazardMask   uint16 = 0x03FF
	ReservedMask uint16 = 0xF000
)

// FlagNames are the canonical names, indexed by bit number.
var FlagNames = [12]string{"missing", "zeroed", "overflowed", "corrupted", "out_of_order",
	"too_rapid", "infrequent", "delayed", "coordination", "degradation", "unchecked", "summarised"}

// FormatVersion is the verdict format version.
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

// Action of a verdict.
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

// ParseAction parses an action name.
func ParseAction(s string) (Action, bool) {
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

// ParseRung parses a rung name.
func ParseRung(s string) (Rung, bool) {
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

// VerdictSize is the wire size of a verdict.
const VerdictSize = 16

// Bytes encodes the verdict as the 16-byte little-endian wire record.
func (v Verdict) Bytes() [16]byte {
	var b [16]byte
	b[0] = v.Confidence
	b[1] = uint8(v.Action)
	binary.LittleEndian.PutUint16(b[2:], v.Flags)
	binary.LittleEndian.PutUint32(b[4:], v.Suppressed)
	binary.LittleEndian.PutUint32(b[8:], v.LagMs)
	b[12] = v.FormatVersion
	b[13] = uint8(v.Rung)
	binary.LittleEndian.PutUint16(b[14:], v.ThresholdVersion)
	return b
}

// DecodeError reasons.
type DecodeError string

func (e DecodeError) Error() string { return string(e) }

const (
	ErrBadAction      DecodeError = "bad action"
	ErrBadRung        DecodeError = "bad rung"
	ErrReservedFlags  DecodeError = "reserved flags set"
	ErrUnknownVersion DecodeError = "unknown format version"
)

// DecodeVerdict decodes and validates a wire record.
func DecodeVerdict(b [16]byte) (Verdict, error) {
	if b[12] != FormatVersion {
		return Verdict{}, ErrUnknownVersion
	}
	f := binary.LittleEndian.Uint16(b[2:])
	if f&ReservedMask != 0 {
		return Verdict{}, ErrReservedFlags
	}
	if b[1] > 4 {
		return Verdict{}, ErrBadAction
	}
	if b[13] > 3 {
		return Verdict{}, ErrBadRung
	}
	return Verdict{
		Confidence: b[0], Action: Action(b[1]), Flags: f,
		Suppressed: binary.LittleEndian.Uint32(b[4:]), LagMs: binary.LittleEndian.Uint32(b[8:]),
		FormatVersion: b[12], Rung: Rung(b[13]), ThresholdVersion: binary.LittleEndian.Uint16(b[14:]),
	}, nil
}

// SeriesID is 64-bit FNV-1a of the UTF-8 series name (SPEC.md 3.1).
func SeriesID(name string) uint64 {
	h := uint64(0xcbf29ce484222325)
	for i := 0; i < len(name); i++ {
		h ^= uint64(name[i])
		h *= 0x100000001b3
	}
	return h
}
