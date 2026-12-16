//! The 16-byte verdict (ADR 2).

pub const FORMAT_VERSION: u8 = 1;

/// Flag bits. Hazard `n` (1..=10) is bit `n-1`.
pub mod flags {
    pub const MISSING: u16 = 1 << 0;
    pub const ZEROED: u16 = 1 << 1;
    pub const OVERFLOWED: u16 = 1 << 2;
    pub const CORRUPTED: u16 = 1 << 3;
    pub const OUT_OF_ORDER: u16 = 1 << 4;
    pub const TOO_RAPID: u16 = 1 << 5;
    pub const INFREQUENT: u16 = 1 << 6;
    pub const DELAYED: u16 = 1 << 7;
    pub const COORDINATION: u16 = 1 << 8;
    pub const DEGRADED: u16 = 1 << 9;
    pub const UNCHECKED: u16 = 1 << 10;
    pub const SUMMARISED: u16 = 1 << 11;
    /// The ten hazard bits.
    pub const HAZARD_MASK: u16 = 0x03FF;
    /// Bits 12..15 are reserved and zero in format version 1.
    pub const RESERVED_MASK: u16 = 0xF000;

    /// Confidence penalty per flag, in flag-bit order (ADR 5: integers only).
    pub const PENALTY: [u8; 12] = [255, 150, 160, 200, 100, 60, 80, 90, 80, 40, 30, 0];
}

pub mod action {
    pub const PASS: u8 = 0;
    pub const ANNOTATE: u8 = 1;
    pub const DEDUP: u8 = 2;
    pub const SUMMARISE: u8 = 3;
    pub const SAMPLE: u8 = 4;
    pub const NAMES: [&str; 5] = ["pass", "annotate", "dedup", "summarise", "sample"];
}

/// 16-byte little-endian verdict record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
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
    /// Confidence = 255 minus the saturating sum of the penalties of the set flags.
    pub fn confidence_for(flags: u16) -> u8 {
        let mut total: u32 = 0;
        let mut i = 0;
        while i < 12 {
            if flags & (1 << i) != 0 {
                total += flags::PENALTY[i] as u32;
            }
            i += 1;
        }
        255u8.saturating_sub(total.min(255) as u8)
    }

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

    pub fn from_bytes(b: &[u8; 16]) -> Self {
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
