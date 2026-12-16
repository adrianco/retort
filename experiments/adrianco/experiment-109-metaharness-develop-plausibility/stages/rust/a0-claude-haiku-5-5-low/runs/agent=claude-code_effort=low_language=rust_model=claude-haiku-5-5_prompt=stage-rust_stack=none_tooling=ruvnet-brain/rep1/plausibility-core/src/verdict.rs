//! The 16-byte verdict record (ADR 2) and the flag bit assignment (SPEC section 4).

/// Format version carried in every verdict. Format 1 is defined by `SPEC.md`.
pub const FORMAT_VERSION: u8 = 1;

/// Size of the wire verdict in bytes.
pub const VERDICT_BYTES: usize = 16;

/// Flag bits. Bits 0..=9 are the ten sensor-metric hazards, bits 10 and 11 are
/// meta flags, bits 12..=15 are reserved and must be zero in format 1.
pub mod flag {
    /// Hazard 1: missing updates (hot, timer-driven).
    pub const MISSING: u16 = 1 << 0;
    /// Hazard 2: zeroed value while neighbours are non-zero (cold path).
    pub const ZEROED: u16 = 1 << 1;
    /// Hazard 3: overflowed (above max, or a decrease of a monotonic counter).
    pub const OVERFLOW: u16 = 1 << 2;
    /// Hazard 4: corrupted (non-finite, below min, or a step above max_step).
    pub const CORRUPTED: u16 = 1 << 3;
    /// Hazard 5: out of order (sequence or event time behind the last seen).
    pub const OUT_OF_ORDER: u16 = 1 << 4;
    /// Hazard 6: updates too rapid (per-series or global window budget).
    pub const TOO_RAPID: u16 = 1 << 5;
    /// Hazard 7: updates infrequent (event gap above the expected interval).
    pub const TOO_INFREQUENT: u16 = 1 << 6;
    /// Hazard 8: updates delayed (event-to-arrival lag above the threshold).
    pub const DELAYED: u16 = 1 << 7;
    /// Hazard 9: coordination problem (cold path).
    pub const COORDINATION: u16 = 1 << 8;
    /// Hazard 10: degradation over time (cold path).
    pub const DEGRADATION: u16 = 1 << 9;
    /// Meta: a check that should have run did not (cap, overload, cold path expired).
    pub const UNCHECKED: u16 = 1 << 10;
    /// Meta: the record stands for more than one sample.
    pub const SUMMARISED: u16 = 1 << 11;

    /// Mask of the ten hazard bits.
    pub const HAZARDS: u16 = (1 << 10) - 1;
    /// Mask of every bit defined in format 1.
    pub const DEFINED: u16 = (1 << 12) - 1;
}

/// What the filter did with the samples a record stands for (ADR 2 `action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Action {
    /// One original sample, emitted unchanged (rung 0).
    Pass = 0,
    /// A verdict attached to no sample: a missing-update deadline (timer).
    Annotate = 1,
    /// A run of identical consecutive values (rung 1).
    Dedup = 2,
    /// A window summary (rung 2).
    Summarise = 3,
    /// A kept sample standing for the samples dropped before it (rung 3).
    Sample = 4,
}

impl Action {
    /// The ladder rung that produced a record with this action (`Annotate` has none).
    pub fn rung(self) -> Option<u8> {
        match self {
            Action::Pass => Some(0),
            Action::Dedup => Some(1),
            Action::Summarise => Some(2),
            Action::Sample => Some(3),
            Action::Annotate => None,
        }
    }

    /// Stable lower-case name used in the JSON Lines output.
    pub fn name(self) -> &'static str {
        match self {
            Action::Pass => "pass",
            Action::Annotate => "annotate",
            Action::Dedup => "dedup",
            Action::Summarise => "summarise",
            Action::Sample => "sample",
        }
    }
}

/// Penalty table: subtracted from 255 per set bit of flags 0..=11 (SPEC section 6).
pub type Penalties = [u8; 12];

/// Default penalties (format 1, threshold version 1 defaults; SPEC section 6).
pub const DEFAULT_PENALTIES: Penalties = [
    200, // MISSING
    200, // ZEROED
    200, // OVERFLOW
    200, // CORRUPTED
    120, // OUT_OF_ORDER
    60,  // TOO_RAPID
    80,  // TOO_INFREQUENT
    80,  // DELAYED
    150, // COORDINATION
    100, // DEGRADATION
    100, // UNCHECKED
    0,   // SUMMARISED: summaries are exact, so they cost no confidence
];

/// Confidence = 255 minus the saturating sum of the penalties of the set flag bits.
pub fn confidence(flags: u16, penalties: &Penalties) -> u8 {
    let mut sum: u32 = 0;
    for (bit, p) in penalties.iter().enumerate() {
        if flags & (1u16 << bit) != 0 {
            sum += u32::from(*p);
        }
    }
    255u32.saturating_sub(sum) as u8
}

/// The decoded 16-byte verdict (ADR 2, SPEC section 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub confidence: u8,
    pub action: Action,
    pub flags: u16,
    /// Samples this record stands for beyond itself, saturated at `u32::MAX`.
    pub suppressed: u32,
    /// Largest event-to-arrival lag among the represented samples, in ms.
    pub lag_ms: u32,
    pub format_version: u8,
    pub rung: u8,
    pub threshold_version: u16,
}

/// Errors when decoding a verdict from bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerdictError {
    UnknownAction(u8),
    ReservedFlagSet(u16),
    UnknownFormat(u8),
    BadRung(u8),
}

impl std::fmt::Display for VerdictError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VerdictError::UnknownAction(a) => write!(f, "unknown action {a}"),
            VerdictError::ReservedFlagSet(x) => write!(f, "reserved flag bits set: {x:#06x}"),
            VerdictError::UnknownFormat(v) => write!(f, "unknown format version {v}"),
            VerdictError::BadRung(r) => write!(f, "rung {r} out of range"),
        }
    }
}

impl std::error::Error for VerdictError {}

impl Verdict {
    /// Encode to the 16-byte little-endian wire form.
    ///
    /// Layout: `[0]` confidence, `[1]` action, `[2..4]` flags, `[4..8]` suppressed,
    /// `[8..12]` lag_ms, `[12]` format_version, `[13]` rung, `[14..16]` threshold_version.
    pub fn to_bytes(&self) -> [u8; VERDICT_BYTES] {
        let mut b = [0u8; VERDICT_BYTES];
        b[0] = self.confidence;
        b[1] = self.action as u8;
        b[2..4].copy_from_slice(&self.flags.to_le_bytes());
        b[4..8].copy_from_slice(&self.suppressed.to_le_bytes());
        b[8..12].copy_from_slice(&self.lag_ms.to_le_bytes());
        b[12] = self.format_version;
        b[13] = self.rung;
        b[14..16].copy_from_slice(&self.threshold_version.to_le_bytes());
        b
    }

    /// Decode and validate the 16-byte wire form.
    pub fn from_bytes(b: &[u8; VERDICT_BYTES]) -> Result<Self, VerdictError> {
        let action = match b[1] {
            0 => Action::Pass,
            1 => Action::Annotate,
            2 => Action::Dedup,
            3 => Action::Summarise,
            4 => Action::Sample,
            other => return Err(VerdictError::UnknownAction(other)),
        };
        let flags = u16::from_le_bytes([b[2], b[3]]);
        if flags & !flag::DEFINED != 0 {
            return Err(VerdictError::ReservedFlagSet(flags));
        }
        if b[12] != FORMAT_VERSION {
            return Err(VerdictError::UnknownFormat(b[12]));
        }
        if b[13] > 3 {
            return Err(VerdictError::BadRung(b[13]));
        }
        Ok(Verdict {
            confidence: b[0],
            action,
            flags,
            suppressed: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            format_version: b[12],
            rung: b[13],
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_verdict() -> Verdict {
        Verdict {
            confidence: 0x5A,
            action: Action::Summarise,
            flags: flag::OVERFLOW | flag::SUMMARISED,
            suppressed: 0x0102_0304,
            lag_ms: 0xA0B0_C0D0,
            format_version: FORMAT_VERSION,
            rung: 2,
            threshold_version: 0xBEEF,
        }
    }

    #[test]
    fn wire_size_is_16_bytes() {
        assert_eq!(std::mem::size_of::<[u8; VERDICT_BYTES]>(), 16);
        assert_eq!(sample_verdict().to_bytes().len(), 16);
    }

    #[test]
    fn wire_layout_is_little_endian_and_fixed() {
        let b = sample_verdict().to_bytes();
        assert_eq!(b[0], 0x5A); // confidence
        assert_eq!(b[1], 3); // action = summarise
        assert_eq!(&b[2..4], &(flag::OVERFLOW | flag::SUMMARISED).to_le_bytes());
        assert_eq!(&b[4..8], &[0x04, 0x03, 0x02, 0x01]); // suppressed
        assert_eq!(&b[8..12], &[0xD0, 0xC0, 0xB0, 0xA0]); // lag_ms
        assert_eq!(b[12], FORMAT_VERSION);
        assert_eq!(b[13], 2); // rung
        assert_eq!(&b[14..16], &[0xEF, 0xBE]); // threshold_version
    }

    #[test]
    fn round_trip() {
        let v = sample_verdict();
        assert_eq!(Verdict::from_bytes(&v.to_bytes()), Ok(v));
    }

    #[test]
    fn decode_rejects_reserved_bits_and_bad_fields() {
        let mut b = sample_verdict().to_bytes();
        b[3] |= 0x10; // bit 12
        assert_eq!(
            Verdict::from_bytes(&b),
            Err(VerdictError::ReservedFlagSet(0x1804))
        );
        let mut b = sample_verdict().to_bytes();
        b[1] = 9;
        assert_eq!(Verdict::from_bytes(&b), Err(VerdictError::UnknownAction(9)));
        let mut b = sample_verdict().to_bytes();
        b[12] = 2;
        assert_eq!(Verdict::from_bytes(&b), Err(VerdictError::UnknownFormat(2)));
        let mut b = sample_verdict().to_bytes();
        b[13] = 4;
        assert_eq!(Verdict::from_bytes(&b), Err(VerdictError::BadRung(4)));
    }

    #[test]
    fn flag_bits_match_spec_assignment() {
        assert_eq!(flag::MISSING, 1);
        assert_eq!(flag::DEGRADATION, 1 << 9);
        assert_eq!(flag::UNCHECKED, 1 << 10);
        assert_eq!(flag::SUMMARISED, 1 << 11);
        assert_eq!(flag::HAZARDS.count_ones(), 10);
        assert_eq!(flag::DEFINED.count_ones(), 12);
    }

    #[test]
    fn confidence_is_saturating_subtraction() {
        assert_eq!(confidence(0, &DEFAULT_PENALTIES), 255);
        assert_eq!(confidence(flag::TOO_RAPID, &DEFAULT_PENALTIES), 255 - 60);
        assert_eq!(
            confidence(flag::MISSING | flag::CORRUPTED, &DEFAULT_PENALTIES),
            0
        );
        let all = flag::HAZARDS | flag::UNCHECKED;
        assert_eq!(confidence(all, &DEFAULT_PENALTIES), 0);
        assert_eq!(confidence(flag::SUMMARISED, &DEFAULT_PENALTIES), 255);
    }
}
