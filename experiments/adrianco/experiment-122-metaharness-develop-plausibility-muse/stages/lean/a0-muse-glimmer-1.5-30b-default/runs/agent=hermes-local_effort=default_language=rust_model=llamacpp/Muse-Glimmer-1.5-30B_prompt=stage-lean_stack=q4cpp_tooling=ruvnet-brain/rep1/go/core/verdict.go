package core

import "encoding/binary"

const FormatVersion uint8 = 1

const (
	MISSING      uint16 = 1 << 0
	ZEROED       uint16 = 1 << 1
	OVERFLOW     uint16 = 1 << 2
	CORRUPT      uint16 = 1 << 3
	OUT_OF_ORDER uint16 = 1 << 4
	TOO_RAPID    uint16 = 1 << 5
	INFREQUENT   uint16 = 1 << 6
	DELAYED      uint16 = 1 << 7
	COORDINATION uint16 = 1 << 8
	DEGRADATION  uint16 = 1 << 9
	UNCHECKED    uint16 = 1 << 10
	SUMMARISED   uint16 = 1 << 11

	FlagMissing      = MISSING
	FlagZeroed       = ZEROED
	FlagOverflow     = OVERFLOW
	FlagCorrupt      = CORRUPT
	FlagOutOfOrder   = OUT_OF_ORDER
	FlagTooRapid     = TOO_RAPID
	FlagInfrequent   = INFREQUENT
	FlagDelayed      = DELAYED
	FlagCoordination = COORDINATION
	FlagDegradation  = DEGRADATION
	FlagUnchecked    = UNCHECKED
	FlagSummarised   = SUMMARISED
)

const (
	HazardMask   uint16 = 0x03FF
	DefinedMask  uint16 = 0x0FFF
	ReservedMask uint16 = 0xF000
)

const (
	PASS      uint8 = 0
	ANNOTATE  uint8 = 1
	DEDUP     uint8 = 2
	SUMMARISE uint8 = 3
	SAMPLE    uint8 = 4

	ActionPass      = PASS
	ActionAnnotate  = ANNOTATE
	ActionDedup     = DEDUP
	ActionSummarise = SUMMARISE
	ActionSample    = SAMPLE
)

var Penalty = [12]uint8{255, 150, 150, 150, 60, 40, 60, 80, 100, 100, 32, 0}

func ConfidenceFor(flagBits uint16) uint8 {
	c := uint8(255)
	for bit := 0; bit < len(Penalty); bit++ {
		if flagBits&(1<<uint(bit)) != 0 {
			if Penalty[bit] >= c {
				c = 0
			} else {
				c -= Penalty[bit]
			}
		}
	}
	return c
}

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

const VerdictSize = 16

func (v Verdict) ToBytes() [16]byte {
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

func FromBytes(b [16]byte) Verdict {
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
