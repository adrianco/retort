//! The 16-byte verdict record (SPEC.md §1, ADR 2).
//!
//! Fixed 16-byte little-endian record. Wire layout is produced explicitly by
//! [`Verdict::to_bytes`] / [`Verdict::from_bytes`] so it never depends on a
//! particular struct layout.

/// Format version emitted by this specification.
pub const FORMAT_VERSION: u8 = 1;

// ---- flag bits (SPEC.md §1.1) -------------------------------------------
pub const FLAG_MISSING: u16 = 1 << 0;
pub const FLAG_ZEROED: u16 = 1 << 1;
pub const FLAG_OVERFLOWED: u16 = 1 << 2;
pub const FLAG_CORRUPTED: u16 = 1 << 3;
pub const FLAG_OUT_OF_ORDER: u16 = 1 << 4;
pub const FLAG_TOO_RAPID: u16 = 1 << 5;
pub const FLAG_TOO_INFREQUENT: u16 = 1 << 6;
pub const FLAG_DELAYED: u16 = 1 << 7;
pub const FLAG_COORDINATION: u16 = 1 << 8;
pub const FLAG_DEGRADATION: u16 = 1 << 9;
pub const FLAG_UNCHECKED: u16 = 1 << 10;
pub const FLAG_SUMMARISED: u16 = 1 << 11;

/// Hazard bits 0..=9 (the ten sensor-metric hazards).
pub const HAZARD_BITS: u16 = (1 << 10) - 1;
/// Bits that must be zero in format version 1 (SPEC.md §1.1).
pub const RESERVED_BITS: u16 = 0xF000;

// ---- action codes (SPEC.md §3.2) ----------------------------------------
pub const ACTION_PASS: u8 = 0;
pub const ACTION_ANNOTATE: u8 = 1;
pub const ACTION_DEDUP: u8 = 2;
pub const ACTION_SUMMARISE: u8 = 3;
pub const ACTION_SAMPLE: u8 = 4;

// ---- rung codes (SPEC.md §5.1) ------------------------------------------
pub const RUNG_PASS: u8 = 0;
pub const RUNG_DEDUP: u8 = 1;
pub const RUNG_SUMMARISE: u8 = 2;
pub const RUNG_SAMPLE: u8 = 3;

// ---- penalty table (SPEC.md §3.3) ---------------------------------------
pub const PENALTY_MISSING: u16 = 80;
pub const PENALTY_ZEROED: u16 = 70;
pub const PENALTY_OVERFLOWED: u16 = 70;
pub const PENALTY_CORRUPTED: u16 = 90;
pub const PENALTY_OUT_OF_ORDER: u16 = 50;
pub const PENALTY_TOO_RAPID: u16 = 40;
pub const PENALTY_TOO_INFREQUENT: u16 = 40;
pub const PENALTY_DELAYED: u16 = 50;
pub const PENALTY_COORDINATION: u16 = 60;
pub const PENALTY_DEGRADATION: u16 = 60;
pub const PENALTY_UNCHECKED: u16 = 20;
pub const PENALTY_SUMMARISED: u16 = 10;

/// Sum of penalties for the set flag bits, clamped to 255 (SPEC.md §3.3).
pub fn penalty(flags: u16) -> u16 {
    let mut total: u16 = 0;
    if flags & FLAG_MISSING != 0 {
        total += PENALTY_MISSING;
    }
    if flags & FLAG_ZEROED != 0 {
        total += PENALTY_ZEROED;
    }
    if flags & FLAG_OVERFLOWED != 0 {
        total += PENALTY_OVERFLOWED;
    }
    if flags & FLAG_CORRUPTED != 0 {
        total += PENALTY_CORRUPTED;
    }
    if flags & FLAG_OUT_OF_ORDER != 0 {
        total += PENALTY_OUT_OF_ORDER;
    }
    if flags & FLAG_TOO_RAPID != 0 {
        total += PENALTY_TOO_RAPID;
    }
    if flags & FLAG_TOO_INFREQUENT != 0 {
        total += PENALTY_TOO_INFREQUENT;
    }
    if flags & FLAG_DELAYED != 0 {
        total += PENALTY_DELAYED;
    }
    if flags & FLAG_COORDINATION != 0 {
        total += PENALTY_COORDINATION;
    }
    if flags & FLAG_DEGRADATION != 0 {
        total += PENALTY_DEGRADATION;
    }
    if flags & FLAG_UNCHECKED != 0 {
        total += PENALTY_UNCHECKED;
    }
    if flags & FLAG_SUMMARISED != 0 {
        total += PENALTY_SUMMARISED;
    }
    total.min(255)
}

/// Confidence from flags: `255 - penalty`, saturating at 0 (SPEC.md §3.3).
#[inline]
pub fn confidence(flags: u16) -> u8 {
    255u16.saturating_sub(penalty(flags)) as u8
}

/// Action for a rung-0 sample given its flags (SPEC.md §3.2): ANNOTATE if any
/// hazard bit (0..=9) is set, else PASS.
#[inline]
pub fn action_rung0(flags: u16) -> u8 {
    if flags & HAZARD_BITS != 0 {
        ACTION_ANNOTATE
    } else {
        ACTION_PASS
    }
}

/// Action for a sample at a non-zero rung (SPEC.md §3.2).
#[inline]
pub fn action_rung(rung: u8) -> u8 {
    match rung {
        RUNG_DEDUP => ACTION_DEDUP,
        RUNG_SUMMARISE => ACTION_SUMMARISE,
        _ => ACTION_SAMPLE,
    }
}

/// The 16-byte verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    /// Construct a verdict, computing confidence from flags.
    pub fn new(
        flags: u16,
        action: u8,
        suppressed: u32,
        lag_ms: u32,
        rung: u8,
        threshold_version: u16,
    ) -> Verdict {
        Verdict {
            confidence: confidence(flags),
            action,
            flags,
            suppressed,
            lag_ms,
            format_version: FORMAT_VERSION,
            rung,
            threshold_version,
        }
    }

    /// Encode to the 16-byte little-endian wire form (SPEC.md §1).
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

    /// Decode from the 16-byte little-endian wire form.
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

    /// True if reserved bits 12..=15 are zero (invariant 7, SPEC.md §13).
    pub fn reserved_bits_zero(&self) -> bool {
        self.flags & RESERVED_BITS == 0
    }
}

impl Default for Verdict {
    fn default() -> Self {
        Verdict {
            confidence: 255,
            action: ACTION_PASS,
            flags: 0,
            suppressed: 0,
            lag_ms: 0,
            format_version: FORMAT_VERSION,
            rung: RUNG_PASS,
            threshold_version: 0,
        }
    }
}

/// The name of an action code (for OTLP attributes / corpus JSON).
pub fn action_name(action: u8) -> &'static str {
    match action {
        ACTION_PASS => "pass",
        ACTION_ANNOTATE => "annotate",
        ACTION_DEDUP => "dedup",
        ACTION_SUMMARISE => "summarise",
        ACTION_SAMPLE => "sample",
        _ => "unknown",
    }
}

/// The name of a rung code.
pub fn rung_name(rung: u8) -> &'static str {
    match rung {
        RUNG_PASS => "pass",
        RUNG_DEDUP => "dedup",
        RUNG_SUMMARISE => "summarise",
        RUNG_SAMPLE => "sample",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_roundtrip() {
        let v = Verdict {
            confidence: 200,
            action: ACTION_ANNOTATE,
            flags: FLAG_MISSING | FLAG_UNCHECKED,
            suppressed: 7,
            lag_ms: 123456,
            format_version: FORMAT_VERSION,
            rung: RUNG_DEDUP,
            threshold_version: 9,
        };
        let b = v.to_bytes();
        assert_eq!(b.len(), 16);
        assert_eq!(Verdict::from_bytes(&b), v);
    }

    #[test]
    fn wire_layout_offsets() {
        let v = Verdict {
            confidence: 0xAB,
            action: 0xCD,
            flags: 0x1234,
            suppressed: 0xDEADBEEF,
            lag_ms: 0x01020304,
            format_version: 1,
            rung: 3,
            threshold_version: 0x0506,
        };
        let b = v.to_bytes();
        assert_eq!(b[0], 0xAB);
        assert_eq!(b[1], 0xCD);
        assert_eq!(b[2], 0x34); // flags LE
        assert_eq!(b[3], 0x12);
        assert_eq!(b[4], 0xEF); // suppressed LE
        assert_eq!(b[12], 1);
        assert_eq!(b[13], 3);
        assert_eq!(b[14], 0x06); // threshold LE
        assert_eq!(b[15], 0x05);
    }

    #[test]
    fn confidence_saturates() {
        // all hazard bits + unchecked + summarised
        let all = HAZARD_BITS | FLAG_UNCHECKED | FLAG_SUMMARISED;
        assert_eq!(confidence(all), 0);
        assert_eq!(confidence(0), 255);
        assert_eq!(confidence(FLAG_UNCHECKED), 235);
    }

    #[test]
    fn action_rules() {
        assert_eq!(action_rung0(0), ACTION_PASS);
        assert_eq!(action_rung0(FLAG_UNCHECKED), ACTION_PASS); // not a hazard bit
        assert_eq!(action_rung0(FLAG_MISSING), ACTION_ANNOTATE);
        assert_eq!(action_rung(RUNG_DEDUP), ACTION_DEDUP);
        assert_eq!(action_rung(RUNG_SUMMARISE), ACTION_SUMMARISE);
        assert_eq!(action_rung(RUNG_SAMPLE), ACTION_SAMPLE);
    }

    #[test]
    fn reserved_bits() {
        let mut v = Verdict::default();
        assert!(v.reserved_bits_zero());
        v.flags |= 1 << 12;
        assert!(!v.reserved_bits_zero());
    }
}
