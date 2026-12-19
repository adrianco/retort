//! The 16-byte verdict (ADR 2, SPEC.md sections 1 to 3).

/// Format version written into every verdict.
pub const FORMAT_VERSION: u8 = 1;

/// Flag bits. Bit `h-1` is hazard `h` of DESIGN.md.
pub mod flag {
    pub const MISSING: u16 = 1 << 0;
    pub const ZEROED: u16 = 1 << 1;
    pub const OVERFLOW: u16 = 1 << 2;
    pub const CORRUPT: u16 = 1 << 3;
    pub const OUT_OF_ORDER: u16 = 1 << 4;
    pub const TOO_RAPID: u16 = 1 << 5;
    pub const INFREQUENT: u16 = 1 << 6;
    pub const DELAYED: u16 = 1 << 7;
    pub const COORDINATION: u16 = 1 << 8;
    pub const DEGRADATION: u16 = 1 << 9;
    pub const UNCHECKED: u16 = 1 << 10;
    pub const SUMMARISED: u16 = 1 << 11;
}

/// Hazard bits (1 to 10).
pub const HAZARD_MASK: u16 = 0x03FF;
/// Hazards whose verdict comes from the cold path (2, 4, 9, 10).
pub const COLD_MASK: u16 = flag::ZEROED | flag::CORRUPT | flag::COORDINATION | flag::DEGRADATION;
/// Bits that make a passing sample an `annotate` rather than a `pass`.
pub const ANNOTATE_MASK: u16 = 0x07FF;

/// Action codes (SPEC.md section 1).
pub mod action {
    pub const PASS: u8 = 0;
    pub const ANNOTATE: u8 = 1;
    pub const DEDUP: u8 = 2;
    pub const SUMMARISE: u8 = 3;
    pub const SAMPLE: u8 = 4;
}

/// Penalty per flag bit, bit order (SPEC.md section 3).
const PENALTY: [u8; 12] = [255, 200, 200, 150, 60, 30, 40, 60, 100, 80, 100, 0];

/// Confidence for a flag set: `255` minus the saturating sum of the penalties.
pub fn confidence(flags: u16) -> u8 {
    let mut penalty: u32 = 0;
    for (bit, p) in PENALTY.iter().enumerate() {
        if flags & (1 << bit) != 0 {
            penalty += *p as u32;
        }
    }
    255u32.saturating_sub(penalty) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    /// Encodes the verdict as the 16-byte little-endian wire record.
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

    /// Decodes the 16-byte wire record.
    pub fn from_bytes(b: [u8; 16]) -> Verdict {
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
