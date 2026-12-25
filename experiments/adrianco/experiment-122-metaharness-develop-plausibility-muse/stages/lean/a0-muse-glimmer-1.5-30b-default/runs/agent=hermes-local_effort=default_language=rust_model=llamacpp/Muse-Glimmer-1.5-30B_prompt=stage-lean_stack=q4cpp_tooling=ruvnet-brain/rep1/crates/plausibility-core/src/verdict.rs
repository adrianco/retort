//! The 16-byte verdict (ADR 2) and the fixed confidence penalty table (SPEC.md section 3).

/// Format version written into every verdict. Version 1 is the layout in ADR 2.
pub const FORMAT_VERSION: u8 = 1;

/// Flag bits. Bit assignment is part of format version 1 and is identical in every
/// implementation. Bits 12 to 15 are reserved and must be zero.
pub mod flags {
    /// Hazard 1: missing updates (staleness deadline passed).
    pub const MISSING: u16 = 1 << 0;
    /// Hazard 2: zeroed. Decided by the cold path only.
    pub const ZEROED: u16 = 1 << 1;
    /// Hazard 3: overflowed (outside the type range, sign flip, counter reset or wrap).
    pub const OVERFLOW: u16 = 1 << 2;
    /// Hazard 4: corrupted (non-finite, outside physical bounds, or a step above `max_step`).
    pub const CORRUPT: u16 = 1 << 3;
    /// Hazard 5: out of order (sequence number or event time went backwards).
    pub const OUT_OF_ORDER: u16 = 1 << 4;
    /// Hazard 6: updates too rapid (series or global window budget exceeded).
    pub const TOO_RAPID: u16 = 1 << 5;
    /// Hazard 7: updates infrequent (interval stretched against the series baseline).
    pub const INFREQUENT: u16 = 1 << 6;
    /// Hazard 8: updates delayed (event-to-arrival lag above its baseline).
    pub const DELAYED: u16 = 1 << 7;
    /// Hazard 9: coordination problem. Decided by the cold path only.
    pub const COORDINATION: u16 = 1 << 8;
    /// Hazard 10: degradation over time. Decided by the cold path only.
    pub const DEGRADATION: u16 = 1 << 9;
    /// No valid cold-path result covers this sample: hazards 2, 4, 9 and 10 are unknown.
    pub const UNCHECKED: u16 = 1 << 10;
    /// The record stands for more than one sample (or the ladder dropped some).
    pub const SUMMARISED: u16 = 1 << 11;

    /// Bits 0 to 9: the ten hazards.
    pub const HAZARD_MASK: u16 = 0x03FF;
    /// Bits 0 to 11: every defined flag.
    pub const DEFINED_MASK: u16 = 0x0FFF;
    /// Bits 12 to 15: reserved, must be zero in format version 1.
    pub const RESERVED_MASK: u16 = 0xF000;
}

/// Action codes.
pub mod action {
    pub const PASS: u8 = 0;
    pub const ANNOTATE: u8 = 1;
    pub const DEDUP: u8 = 2;
    pub const SUMMARISE: u8 = 3;
    pub const SAMPLE: u8 = 4;
}

/// Confidence penalty per flag bit (index = bit number), subtracted from 255 with
/// saturation. Fixed in format version 1 (ADR 2: calibration changes the table, not the format).
pub const PENALTY: [u8; 12] = [
    255, // MISSING: the record carries no value, so confidence is 0.
    150, // ZEROED
    150, // OVERFLOW
    150, // CORRUPT
    60,  // OUT_OF_ORDER
    40,  // TOO_RAPID
    60,  // INFREQUENT
    80,  // DELAYED
    100, // COORDINATION
    100, // DEGRADATION
    32,  // UNCHECKED: unknown is not fine.
    0,   // SUMMARISED: suppression is reported, not penalised (ADR 6 invariant).
];

/// Confidence for a set of flags: 255 minus the penalties, saturating at 0.
#[inline]
pub fn confidence_for(flag_bits: u16) -> u8 {
    let mut c: u8 = 255;
    let mut bit = 0;
    while bit < PENALTY.len() {
        if flag_bits & (1 << bit) != 0 {
            c = c.saturating_sub(PENALTY[bit]);
        }
        bit += 1;
    }
    c
}

/// The 16-byte verdict record.
///
/// Field order and sizes follow ADR 2. With `repr(C)` the fields have no padding, so the
/// size is exactly 16 bytes; `to_bytes` writes the little-endian wire layout explicitly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(C)]
pub struct Verdict {
    pub confidence: u8,
    pub action: u8,
    pub flags: u16,
    pub suppressed: u32,
    pub lag_ms: u32,
    pub format_version: u8,
    pub rung: u8,
    pub threshold_version: u16,
}

impl Verdict {
    pub const SIZE: usize = 16;

    /// Little-endian wire layout:
    /// `[0] confidence, [1] action, [2..4] flags, [4..8] suppressed, [8..12] lag_ms,
    ///  [12] format_version, [13] rung, [14..16] threshold_version`.
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[0] = self.confidence;
        b[1] = self.action;
        b[2..4].copy_from_slice(&self.flags.to_le_bytes());
        b[4..8].copy_from_slice(&self.suppressed.to_le_bytes());
        b[8..12].copy_from_slice(&self.lag_ms.to_le_bytes());
        b[12] = self.format_version;
        b[13] = self.rung;
        b[14..16].copy_from_slice(&self.threshold_version.to_le_bytes());
        b
    }

    pub fn from_bytes(b: &[u8; 16]) -> Verdict {
        Verdict {
            confidence: b[0],
            action: b[1],
            flags: u16::from_le_bytes([b[2], b[3]]),
            suppressed: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            format_version: b[12],
            rung: b[13],
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_is_sixteen_bytes_and_round_trips() {
        assert_eq!(std::mem::size_of::<Verdict>(), 16);
        let v = Verdict {
            confidence: 7,
            action: action::DEDUP,
            flags: flags::CORRUPT | flags::SUMMARISED,
            suppressed: 0xDEAD_BEEF,
            lag_ms: 0x0102_0304,
            format_version: FORMAT_VERSION,
            rung: 2,
            threshold_version: 0xABCD,
        };
        let b = v.to_bytes();
        assert_eq!(b[0], 7);
        assert_eq!(b[1], 2);
        assert_eq!(&b[2..4], &(flags::CORRUPT | flags::SUMMARISED).to_le_bytes());
        assert_eq!(&b[4..8], &[0xEF, 0xBE, 0xAD, 0xDE]);
        assert_eq!(&b[8..12], &[0x04, 0x03, 0x02, 0x01]);
        assert_eq!(b[12], 1);
        assert_eq!(b[13], 2);
        assert_eq!(&b[14..16], &[0xCD, 0xAB]);
        assert_eq!(Verdict::from_bytes(&b), v);
    }

    #[test]
    fn flag_bits_match_the_hazard_numbering() {
        assert_eq!(flags::MISSING, 1 << 0); // hazard 1
        assert_eq!(flags::DEGRADATION, 1 << 9); // hazard 10
        assert_eq!(flags::UNCHECKED, 1 << 10);
        assert_eq!(flags::SUMMARISED, 1 << 11);
        assert_eq!(flags::HAZARD_MASK | flags::UNCHECKED | flags::SUMMARISED, flags::DEFINED_MASK);
        assert_eq!(flags::DEFINED_MASK | flags::RESERVED_MASK, 0xFFFF);
    }

    #[test]
    fn confidence_saturates_and_penalises_each_flag() {
        assert_eq!(confidence_for(0), 255);
        assert_eq!(confidence_for(flags::MISSING), 0);
        assert_eq!(confidence_for(flags::SUMMARISED), 255);
        assert_eq!(confidence_for(flags::TOO_RAPID), 255 - 40);
        assert_eq!(
            confidence_for(flags::TOO_RAPID | flags::OUT_OF_ORDER),
            255 - 40 - 60
        );
        // Many penalties must not wrap around.
        assert_eq!(confidence_for(flags::HAZARD_MASK | flags::UNCHECKED), 0);
    }
}
