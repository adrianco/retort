//! The 16-byte verdict (ADR 2) and flag/action/rung constants (SPEC.md section 2).

pub const FORMAT_VERSION: u8 = 1;

pub mod flags {
    pub const MISSING: u16 = 1 << 0; // hazard 1
    pub const ZEROED: u16 = 1 << 1; // hazard 2 (cold)
    pub const OVERFLOWED: u16 = 1 << 2; // hazard 3
    pub const CORRUPTED: u16 = 1 << 3; // hazard 4 (hot bounds + cold redundancy)
    pub const OUT_OF_ORDER: u16 = 1 << 4; // hazard 5
    pub const TOO_RAPID: u16 = 1 << 5; // hazard 6
    pub const INFREQUENT: u16 = 1 << 6; // hazard 7
    pub const DELAYED: u16 = 1 << 7; // hazard 8
    pub const COORDINATION: u16 = 1 << 8; // hazard 9 (cold)
    pub const DEGRADED: u16 = 1 << 9; // hazard 10 (cold)
    pub const UNCHECKED: u16 = 1 << 10;
    pub const SUMMARISED: u16 = 1 << 11;
    /// Bits 12..15 are reserved and MUST be zero in format version 1.
    pub const RESERVED_MASK: u16 = 0xF000;
    /// The ten hazard bits.
    pub const HAZARD_MASK: u16 = 0x03FF;
    /// Hazards only the cold path can publish (2, 4, 9, 10).
    pub const COLD_MASK: u16 = ZEROED | CORRUPTED | COORDINATION | DEGRADED;

    pub const NAMES: [&str; 12] = [
        "missing", "zeroed", "overflowed", "corrupted", "out_of_order", "too_rapid",
        "infrequent", "delayed", "coordination", "degraded", "unchecked", "summarised",
    ];
}

/// Confidence penalties per flag bit (SPEC.md section 2.3).
pub const PENALTY: [u8; 12] = [200, 120, 220, 220, 80, 60, 60, 100, 80, 40, 100, 0];

#[inline]
pub fn confidence_for(flag_bits: u16) -> u8 {
    let mut c: u8 = 255;
    let mut i = 0;
    while i < 12 {
        if flag_bits & (1 << i) != 0 {
            c = c.saturating_sub(PENALTY[i]);
        }
        i += 1;
    }
    c
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Action {
    Pass = 0,
    Annotate = 1,
    Dedup = 2,
    Summarise = 3,
    Sample = 4,
}

impl Action {
    pub fn name(self) -> &'static str {
        ["pass", "annotate", "dedup", "summarise", "sample"][self as usize]
    }
    pub fn from_u8(v: u8) -> Option<Action> {
        Some(match v {
            0 => Action::Pass,
            1 => Action::Annotate,
            2 => Action::Dedup,
            3 => Action::Summarise,
            4 => Action::Sample,
            _ => return None,
        })
    }
}

pub const RUNG_NAMES: [&str; 4] = ["pass", "dedup", "summarise", "sample"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub confidence: u8,
    pub action: Action,
    pub flags: u16,
    pub suppressed: u32,
    pub lag_ms: u32,
    pub format_version: u8,
    pub rung: u8,
    pub threshold_version: u16,
}

impl Verdict {
    /// Little-endian 16-byte wire form: confidence, action, flags, suppressed,
    /// lag_ms, format_version, rung, threshold_version.
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut b = [0u8; 16];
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

    pub fn from_bytes(b: &[u8; 16]) -> Option<Verdict> {
        Some(Verdict {
            confidence: b[0],
            action: Action::from_u8(b[1])?,
            flags: u16::from_le_bytes([b[2], b[3]]),
            suppressed: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            format_version: b[12],
            rung: b[13],
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        })
    }
}
