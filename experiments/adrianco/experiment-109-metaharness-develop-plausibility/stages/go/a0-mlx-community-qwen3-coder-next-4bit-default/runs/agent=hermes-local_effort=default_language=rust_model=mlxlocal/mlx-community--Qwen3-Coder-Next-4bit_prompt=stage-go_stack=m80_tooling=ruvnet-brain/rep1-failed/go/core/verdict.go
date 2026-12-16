// Copyright 2026 Plausibility Authors
// SPDX-License-Identifier: Apache-2.0

// Package verdict implements the 16-byte verdict record (ADR 2, SPEC.md section 2).
package core

import (
	"encoding/binary"
	"fmt"
)

// Flag bits. Bit i (0..=11) is hazard i+1 for 0..=9, plus UNCHECKED and SUMMARISED.
const (
	FlagMissing      = 1 << 0  // hazard 1
	FlagZeroed       = 1 << 1  // hazard 2 (cold)
	FlagOverflow     = 1 << 2  // hazard 3
	FlagCorrupted    = 1 << 3  // hazard 4
	FlagOutOfOrder   = 1 << 4  // hazard 5
	FlagTooRapid     = 1 << 5  // hazard 6
	FlagInfrequent   = 1 << 6  // hazard 7
	FlagDelayed      = 1 << 7  // hazard 8
	FlagCoordination = 1 << 8  // hazard 9 (cold)
	FlagDegradation  = 1 << 9  // hazard 10 (cold)
	FlagUnchecked    = 1 << 10
	FlagSummarised   = 1 << 11

	FlagHazardMask    = 0x03FF  // bits 0..=9
	FlagReservedMask  = 0xF000  // bits 12..=15, MUST be zero in format version 1
)

// Default confidence penalties, indexed by flag bit (SPEC.md 2.3).
var DefaultPenalties = [12]uint8{
	255, 128, 192, 192, 96, 32, 64, 64, 64, 64, 32, 0,
}

// Confidence: 255 minus the saturating sum of the penalties of every set flag.
func Confidence(flags uint16, penalties *[12]uint8) uint8 {
	if penalties == nil {
		penalties = &DefaultPenalties
	}
	c := uint8(255)
	for i := 0; i < 12; i++ {
		if flags&(1<<uint(i)) != 0 {
			c = saturatingSub(c, penalties[i])
		}
	}
	return c
}

// Action enumeration.
type Action uint8

const (
	ActionPass      Action = 0
	ActionAnnotate  Action = 1
	ActionDedup     Action = 2
	ActionSummarise Action = 3
	ActionSample    Action = 4
)

func (a Action) Name() string {
	switch a {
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
		return fmt.Sprintf("unknown(%d)", a)
	}
}

func (a Action) String() string {
	return a.Name()
}

func ActionFromName(s string) Action {
	switch s {
	case "pass":
		return ActionPass
	case "annotate":
		return ActionAnnotate
	case "dedup":
		return ActionDedup
	case "summarise":
		return ActionSummarise
	case "sample":
		return ActionSample
	default:
		return ActionPass
	}
}

// Rung enumeration.
type Rung uint8

const (
	RungPass      Rung = 0
	RungDedup     Rung = 1
	RungSummarise Rung = 2
	RungSample    Rung = 3
)

func (r Rung) Name() string {
	switch r {
	case RungPass:
		return "pass"
	case RungDedup:
		return "dedup"
	case RungSummarise:
		return "summarise"
	case RungSample:
		return "sample"
	default:
		return fmt.Sprintf("unknown(%d)", r)
	}
}

func (r Rung) String() string {
	return r.Name()
}

func RungFromName(s string) Rung {
	switch s {
	case "pass":
		return RungPass
	case "dedup":
		return RungDedup
	case "summarise":
		return RungSummarise
	case "sample":
		return RungSample
	default:
		return RungPass
	}
}

const FormatVersion = 1

// Verdict is the 16-byte wire record (ADR 2).
type Verdict struct {
	Confidence      uint8
	Action          Action
	Flags           uint16
	Suppressed      uint32
	LagMs           uint32
	FormatVersion   uint8
	Rung            Rung
	ThresholdVersion uint16
}

// Encode as the 16-byte little-endian wire record.
func (v *Verdict) ToBytes() [16]byte {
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

// Decode from the 16-byte little-endian wire record.
func VerdictFromBytes(b [16]byte) (*Verdict, error) {
	if b[12] != FormatVersion {
		return nil, fmt.Errorf("unknown format version %d", b[12])
	}
	flags := binary.LittleEndian.Uint16(b[2:4])
	if flags&FlagReservedMask != 0 {
		return nil, fmt.Errorf("reserved flag bits set: 0x%04x", flags&FlagReservedMask)
	}
	action := Action(b[1])
	if action > ActionSample {
		return nil, fmt.Errorf("invalid action %d", b[1])
	}
	rung := Rung(b[13])
	if rung > RungSample {
		return nil, fmt.Errorf("invalid rung %d", b[13])
	}
	return &Verdict{
		Confidence:      b[0],
		Action:          action,
		Flags:           flags,
		Suppressed:      binary.LittleEndian.Uint32(b[4:8]),
		LagMs:           binary.LittleEndian.Uint32(b[8:12]),
		FormatVersion:   b[12],
		Rung:            rung,
		ThresholdVersion: binary.LittleEndian.Uint16(b[14:16]),
	}, nil
}

func saturatingSub(a, b uint8) uint8 {
	if a >= b {
		return a - b
	}
	return 0
}
