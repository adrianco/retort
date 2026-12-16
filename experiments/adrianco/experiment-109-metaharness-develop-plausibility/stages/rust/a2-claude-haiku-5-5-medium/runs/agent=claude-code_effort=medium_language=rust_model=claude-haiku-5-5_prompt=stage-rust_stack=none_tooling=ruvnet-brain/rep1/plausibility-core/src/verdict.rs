//! The 16-byte verdict (SPEC.md section 3, ADR 2).

/// Format version written into every verdict.
pub const FORMAT_VERSION: u8 = 1;

/// Size of the encoded verdict in bytes.
pub const VERDICT_BYTES: usize = 16;

/// Flag bits. Bits 0..=9 are the ten hazards in DESIGN.md order; bits 10 and
/// 11 are the non-hazard markers; bits 12..=15 are reserved and must be zero.
pub mod flags {
    pub const MISSING: u16 = 1 << 0; // hazard 1
    pub const ZEROED: u16 = 1 << 1; // hazard 2 (cold path)
    pub const OVERFLOW: u16 = 1 << 2; // hazard 3
    pub const CORRUPT: u16 = 1 << 3; // hazard 4
    pub const OUT_OF_ORDER: u16 = 1 << 4; // hazard 5
    pub const TOO_RAPID: u16 = 1 << 5; // hazard 6
    pub const INFREQUENT: u16 = 1 << 6; // hazard 7
    pub const DELAYED: u16 = 1 << 7; // hazard 8
    pub const COORDINATION: u16 = 1 << 8; // hazard 9 (cold path)
    pub const DEGRADATION: u16 = 1 << 9; // hazard 10 (cold path)
    pub const UNCHECKED: u16 = 1 << 10;
    pub const SUMMARISED: u16 = 1 << 11;

    /// Mask of the ten hazard bits.
    pub const HAZARDS: u16 = 0x03FF;
    /// Mask of the reserved bits, which must be zero in format version 1.
    pub const RESERVED: u16 = 0xF000;
}

/// Action codes (SPEC.md section 3.2).
pub mod action {
    pub const PASS: u8 = 0;
    pub const ANNOTATE: u8 = 1;
    pub const DEDUP: u8 = 2;
    pub const SUMMARISE: u8 = 3;
    pub const SAMPLE: u8 = 4;
}

/// Confidence penalty per flag (SPEC.md section 3.3). Fixed in format version 1.
pub const PENALTIES: [(u16, u8); 11] = [
    (flags::MISSING, 255),
    (flags::ZEROED, 255),
    (flags::OVERFLOW, 200),
    (flags::CORRUPT, 255),
    (flags::OUT_OF_ORDER, 80),
    (flags::TOO_RAPID, 60),
    (flags::INFREQUENT, 60),
    (flags::DELAYED, 80),
    (flags::COORDINATION, 120),
    (flags::DEGRADATION, 100),
    (flags::UNCHECKED, 127),
];

/// Confidence = 255 minus the sum of the penalties of the set flags, saturating at 0.
pub fn confidence_for(flags: u16) -> u8 {
    let mut total: u32 = 0;
    for (bit, penalty) in PENALTIES {
        if flags & bit != 0 {
            total += penalty as u32;
        }
    }
    255u32.saturating_sub(total) as u8
}

/// The verdict record. Field order and encoding are fixed by [`Verdict::to_bytes`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    /// Encode as 16 little-endian bytes:
    /// `[0]` confidence, `[1]` action, `[2..4]` flags, `[4..8]` suppressed,
    /// `[8..12]` lag_ms, `[12]` format_version, `[13]` rung, `[14..16]` threshold_version.
    pub fn to_bytes(&self) -> [u8; VERDICT_BYTES] {
        let mut b = [0u8; VERDICT_BYTES];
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

    /// Decode the layout produced by [`Verdict::to_bytes`].
    pub fn from_bytes(b: &[u8; VERDICT_BYTES]) -> Self {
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
