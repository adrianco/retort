// Package core is the native Go port of the Plausibility hot path (ADR 3, SPEC.md).
//
// It mirrors crates/plausibility-core rule for rule: the same flag bits, the same
// 16-byte verdict, the same integer arithmetic and the same record order. It has no
// dependencies and does not use cgo. The golden corpus (corpus/) checks that its
// output is identical to the Rust reference (ADR 4).
package core

import "errors"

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
	FlagUnchecked    uint16 = 1 << 10 // cold validity expired
	FlagSummarised   uint16 = 1 << 11 // aggregate of more than one sample

	// HazardMask covers the ten hazard bits. ReservedMask (bits 12..15) MUST be zero.
	HazardMask   uint16 = 0x03FF
	ReservedMask uint16 = 0xF000
)

// FlagNames are the canonical names, indexed by bit number.
var FlagNames = [12]string{
	"missing", "zeroed", "overflowed", "corrupted", "out_of_order", "too_rapid",
	"infrequent", "delayed", "coordination", "degradation", "unchecked", "summarised",
}

// FormatVersion is the verdict wire format version (ADR 2).
const FormatVersion uint8 = 1

// VerdictSize is the wire size of a verdict in bytes.
const VerdictSize = 16

// DefaultPenalties are the default confidence penalties, indexed by flag bit (SPEC.md 2.3).
var DefaultPenalties = [12]uint8{255, 128, 192, 192, 96, 32, 64, 64, 64, 64, 32, 0}

// Confidence is 255 minus the saturating sum of the penalties of every set flag.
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

// Action is what the hot path did with a sample (SPEC.md 2.2).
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

// Rung is the spike-ladder rung (ADR 6, SPEC.md 2.2).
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

// Verdict is the 16-byte record attached to every output (ADR 2).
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

// ErrBadVerdict is returned by DecodeVerdict for records a version-1 decoder must reject.
var ErrBadVerdict = errors.New("invalid verdict")

// Bytes encodes the verdict as the 16-byte little-endian wire record.
func (v Verdict) Bytes() [VerdictSize]byte {
	var b [VerdictSize]byte
	b[0] = v.Confidence
	b[1] = byte(v.Action)
	b[2] = byte(v.Flags)
	b[3] = byte(v.Flags >> 8)
	putU32(b[4:8], v.Suppressed)
	putU32(b[8:12], v.LagMs)
	b[12] = v.FormatVersion
	b[13] = byte(v.Rung)
	b[14] = byte(v.ThresholdVersion)
	b[15] = byte(v.ThresholdVersion >> 8)
	return b
}

// DecodeVerdict parses a wire record. It rejects format_version != 1, reserved flag
// bits, action > 4 and rung > 3 (SPEC.md 2.1).
func DecodeVerdict(b [VerdictSize]byte) (Verdict, error) {
	if b[12] != FormatVersion {
		return Verdict{}, ErrBadVerdict
	}
	flags := uint16(b[2]) | uint16(b[3])<<8
	if flags&ReservedMask != 0 {
		return Verdict{}, ErrBadVerdict
	}
	if b[1] > uint8(ActionSample) || b[13] > uint8(RungSample) {
		return Verdict{}, ErrBadVerdict
	}
	return Verdict{
		Confidence:       b[0],
		Action:           Action(b[1]),
		Flags:            flags,
		Suppressed:       getU32(b[4:8]),
		LagMs:            getU32(b[8:12]),
		FormatVersion:    b[12],
		Rung:             Rung(b[13]),
		ThresholdVersion: uint16(b[14]) | uint16(b[15])<<8,
	}, nil
}

func putU32(b []byte, v uint32) {
	b[0] = byte(v)
	b[1] = byte(v >> 8)
	b[2] = byte(v >> 16)
	b[3] = byte(v >> 24)
}

func getU32(b []byte) uint32 {
	return uint32(b[0]) | uint32(b[1])<<8 | uint32(b[2])<<16 | uint32(b[3])<<24
}
