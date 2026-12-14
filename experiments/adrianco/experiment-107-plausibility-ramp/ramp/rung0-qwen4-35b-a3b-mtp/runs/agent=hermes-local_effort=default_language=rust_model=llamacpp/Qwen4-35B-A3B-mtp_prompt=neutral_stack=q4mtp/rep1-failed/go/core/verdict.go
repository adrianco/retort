// The 16-byte verdict record (SPEC.md §1, ADR 2).
//
// Native Go port of plausibility-core/src/verdict.rs. The wire layout is
// produced explicitly by ToBytes / VerdictFromBytes so it never depends on a
// particular struct layout, and the flag-bit / penalty tables are identical to
// the Rust reference (ADR 4: identical verdicts on identical input).

package core

// FormatVersion is the format version emitted by this specification.
const FormatVersion uint8 = 1

// Flag bits (SPEC.md §1.1). Bits 12..=15 are reserved and must be zero.
const (
	FlagMissing       uint16 = 1 << 0
	FlagZeroed        uint16 = 1 << 1
	FlagOverflowed    uint16 = 1 << 2
	FlagCorrupted     uint16 = 1 << 3
	FlagOutOfOrder    uint16 = 1 << 4
	FlagTooRapid      uint16 = 1 << 5
	FlagTooInfrequent uint16 = 1 << 6
	FlagDelayed       uint16 = 1 << 7
	FlagCoordination  uint16 = 1 << 8
	FlagDegradation   uint16 = 1 << 9
	FlagUnchecked     uint16 = 1 << 10
	FlagSummarised    uint16 = 1 << 11
)

// HazardBits covers bits 0..=9 (the ten sensor-metric hazards).
const HazardBits uint16 = (1 << 10) - 1

// ReservedBits must be zero in format version 1 (SPEC.md §1.1).
const ReservedBits uint16 = 0xF000

// Action codes (SPEC.md §3.2).
const (
	ActionPass      uint8 = 0
	ActionAnnotate  uint8 = 1
	ActionDedup     uint8 = 2
	ActionSummarise uint8 = 3
	ActionSample    uint8 = 4
)

// Rung codes (SPEC.md §5.1).
const (
	RungPass      uint8 = 0
	RungDedup     uint8 = 1
	RungSummarise uint8 = 2
	RungSample    uint8 = 3
)

// Penalty table v1 (SPEC.md §3.3).
const (
	PenaltyMissing       uint16 = 80
	PenaltyZeroed        uint16 = 70
	PenaltyOverflowed    uint16 = 70
	PenaltyCorrupted     uint16 = 90
	PenaltyOutOfOrder    uint16 = 50
	PenaltyTooRapid      uint16 = 40
	PenaltyTooInfrequent uint16 = 40
	PenaltyDelayed       uint16 = 50
	PenaltyCoordination  uint16 = 60
	PenaltyDegradation   uint16 = 60
	PenaltyUnchecked     uint16 = 20
	PenaltySummarised    uint16 = 10
)

// Penalty is the sum of penalties for the set flag bits, clamped to 255.
func Penalty(flags uint16) uint16 {
	var total uint16
	if flags&FlagMissing != 0 {
		total += PenaltyMissing
	}
	if flags&FlagZeroed != 0 {
		total += PenaltyZeroed
	}
	if flags&FlagOverflowed != 0 {
		total += PenaltyOverflowed
	}
	if flags&FlagCorrupted != 0 {
		total += PenaltyCorrupted
	}
	if flags&FlagOutOfOrder != 0 {
		total += PenaltyOutOfOrder
	}
	if flags&FlagTooRapid != 0 {
		total += PenaltyTooRapid
	}
	if flags&FlagTooInfrequent != 0 {
		total += PenaltyTooInfrequent
	}
	if flags&FlagDelayed != 0 {
		total += PenaltyDelayed
	}
	if flags&FlagCoordination != 0 {
		total += PenaltyCoordination
	}
	if flags&FlagDegradation != 0 {
		total += PenaltyDegradation
	}
	if flags&FlagUnchecked != 0 {
		total += PenaltyUnchecked
	}
	if flags&FlagSummarised != 0 {
		total += PenaltySummarised
	}
	if total > 255 {
		total = 255
	}
	return total
}

// Confidence from flags: 255 - penalty, saturating at 0 (SPEC.md §3.3).
func Confidence(flags uint16) uint8 {
	return uint8(255 - uint16(Penalty(flags)))
}

// ActionRung0 is the action for a rung-0 sample given its flags: ANNOTATE if
// any hazard bit (0..=9) is set, else PASS (SPEC.md §3.2).
func ActionRung0(flags uint16) uint8 {
	if flags&HazardBits != 0 {
		return ActionAnnotate
	}
	return ActionPass
}

// ActionRung is the action for a sample at a non-zero rung (SPEC.md §3.2).
func ActionRung(rung uint8) uint8 {
	switch rung {
	case RungDedup:
		return ActionDedup
	case RungSummarise:
		return ActionSummarise
	default:
		return ActionSample
	}
}

// Verdict is the 16-byte record.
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

// NewVerdict constructs a verdict, computing confidence from flags.
func NewVerdict(flags uint16, action uint8, suppressed uint32, lagMs uint32, rung uint8, thresholdVersion uint16) Verdict {
	return Verdict{
		Confidence:       Confidence(flags),
		Action:           action,
		Flags:            flags,
		Suppressed:       suppressed,
		LagMs:            lagMs,
		FormatVersion:    FormatVersion,
		Rung:             rung,
		ThresholdVersion: thresholdVersion,
	}
}

// DefaultVerdict mirrors the Rust Default impl.
func DefaultVerdict() Verdict {
	return Verdict{
		Confidence:    255,
		Action:        ActionPass,
		Flags:         0,
		Suppressed:    0,
		LagMs:         0,
		FormatVersion: FormatVersion,
		Rung:          RungPass,
	}
}

// ToBytes encodes to the 16-byte little-endian wire form (SPEC.md §1):
//
//	0      confidence   u8
//	1      action       u8
//	2..4   flags        u16 LE
//	4..8   suppressed   u32 LE
//	8..12  lag_ms       u32 LE
//	12     format_version u8
//	13     rung         u8
//	14..16 threshold_version u16 LE
func (v Verdict) ToBytes() [16]byte {
	var b [16]byte
	b[0] = v.Confidence
	b[1] = v.Action
	b[2] = byte(v.Flags)
	b[3] = byte(v.Flags >> 8)
	b[4] = byte(v.Suppressed)
	b[5] = byte(v.Suppressed >> 8)
	b[6] = byte(v.Suppressed >> 16)
	b[7] = byte(v.Suppressed >> 24)
	b[8] = byte(v.LagMs)
	b[9] = byte(v.LagMs >> 8)
	b[10] = byte(v.LagMs >> 16)
	b[11] = byte(v.LagMs >> 24)
	b[12] = v.FormatVersion
	b[13] = v.Rung
	b[14] = byte(v.ThresholdVersion)
	b[15] = byte(v.ThresholdVersion >> 8)
	return b
}

// VerdictFromBytes decodes from the 16-byte little-endian wire form.
func VerdictFromBytes(b [16]byte) Verdict {
	return Verdict{
		Confidence:       b[0],
		Action:           b[1],
		Flags:            uint16(b[2]) | uint16(b[3])<<8,
		Suppressed:       uint32(b[4]) | uint32(b[5])<<8 | uint32(b[6])<<16 | uint32(b[7])<<24,
		LagMs:            uint32(b[8]) | uint32(b[9])<<8 | uint32(b[10])<<16 | uint32(b[11])<<24,
		FormatVersion:    b[12],
		Rung:             b[13],
		ThresholdVersion: uint16(b[14]) | uint16(b[15])<<8,
	}
}

// ReservedBitsZero reports whether reserved bits 12..=15 are zero
// (invariant 7, SPEC.md §13).
func (v Verdict) ReservedBitsZero() bool {
	return v.Flags&ReservedBits == 0
}

// ActionName is the name of an action code (OTLP attributes / corpus JSON).
func ActionName(action uint8) string {
	switch action {
	case ActionPass:
		return "pass"
	case ActionAnnotate:
		return "annotate"
	case ActionDedup:
		return "dedup"
	case ActionSummarise:
		return "summarise"
	case ActionSample:
		return "sample"
	default:
		return "unknown"
	}
}

// RungName is the name of a rung code.
func RungName(rung uint8) string {
	switch rung {
	case RungPass:
		return "pass"
	case RungDedup:
		return "dedup"
	case RungSummarise:
		return "summarise"
	case RungSample:
		return "sample"
	default:
		return "unknown"
	}
}
