//! The 16-byte verdict (ADR 2, SPEC.md §2-3).

pub const FORMAT_VERSION: u8 = 1;

pub const MISSING: u16 = 1 << 0;
pub const ZEROED: u16 = 1 << 1;
pub const OVERFLOWED: u16 = 1 << 2;
pub const CORRUPTED: u16 = 1 << 3;
pub const OUT_OF_ORDER: u16 = 1 << 4;
pub const TOO_RAPID: u16 = 1 << 5;
pub const INFREQUENT: u16 = 1 << 6;
pub const DELAYED: u16 = 1 << 7;
pub const COORDINATION: u16 = 1 << 8;
pub const DEGRADATION: u16 = 1 << 9;
pub const UNCHECKED: u16 = 1 << 10;
pub const SUMMARISED: u16 = 1 << 11;

/// Bits for the ten hazards.
pub const HAZARD_MASK: u16 = 0x03ff;
/// Hazards the cold path decides (2, 4, 9, 10).
pub const COLD_MASK: u16 = ZEROED | CORRUPTED | COORDINATION | DEGRADATION;
/// Bits 12-15 must be zero in format version 1.
pub const RESERVED_MASK: u16 = 0xf000;

/// Confidence penalty per flag bit, indexed by bit number.
pub const PENALTIES: [u8; 12] = [255, 128, 160, 192, 96, 32, 64, 64, 64, 48, 32, 0];

pub const HAZARD_NAMES: [&str; 10] = [
    "missing",
    "zeroed",
    "overflowed",
    "corrupted",
    "out_of_order",
    "too_rapid",
    "infrequent",
    "delayed",
    "coordination",
    "degradation",
];

/// Flag bit for a hazard name.
pub fn hazard_flag(name: &str) -> Option<u16> {
    HAZARD_NAMES.iter().position(|n| *n == name).map(|i| 1u16 << i)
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
    pub fn as_str(self) -> &'static str {
        ["pass", "annotate", "dedup", "summarise", "sample"][self as usize]
    }
    pub fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Action::Pass,
            1 => Action::Annotate,
            2 => Action::Dedup,
            3 => Action::Summarise,
            4 => Action::Sample,
            _ => return None,
        })
    }
    pub fn parse(s: &str) -> Option<Self> {
        (0..5).map(|i| Action::from_u8(i).unwrap()).find(|a| a.as_str() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Rung {
    Pass = 0,
    Dedup = 1,
    Summarise = 2,
    Sample = 3,
}

impl Rung {
    pub fn as_str(self) -> &'static str {
        ["pass", "dedup", "summarise", "sample"][self as usize]
    }
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Rung::Pass,
            1 => Rung::Dedup,
            2 => Rung::Summarise,
            _ => Rung::Sample,
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        (0..4).map(Rung::from_u8).find(|r| r.as_str() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub confidence: u8,
    pub action: Action,
    pub flags: u16,
    pub suppressed: u32,
    pub lag_ms: u32,
    pub format_version: u8,
    pub rung: Rung,
    pub threshold_version: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    BadAction(u8),
    BadRung(u8),
    BadVersion(u8),
    ReservedBits(u16),
}

impl Verdict {
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[0] = self.confidence;
        b[1] = self.action as u8;
        b[2..4].copy_from_slice(&self.flags.to_le_bytes());
        b[4..8].copy_from_slice(&self.suppressed.to_le_bytes());
        b[8..12].copy_from_slice(&self.lag_ms.to_le_bytes());
        b[12] = self.format_version;
        b[13] = self.rung as u8;
        b[14..16].copy_from_slice(&self.threshold_version.to_le_bytes());
        b
    }

    pub fn from_bytes(b: &[u8; 16]) -> Result<Self, DecodeError> {
        let action = Action::from_u8(b[1]).ok_or(DecodeError::BadAction(b[1]))?;
        let flags = u16::from_le_bytes([b[2], b[3]]);
        if b[12] != FORMAT_VERSION {
            return Err(DecodeError::BadVersion(b[12]));
        }
        if flags & RESERVED_MASK != 0 {
            return Err(DecodeError::ReservedBits(flags));
        }
        if b[13] > 3 {
            return Err(DecodeError::BadRung(b[13]));
        }
        Ok(Verdict {
            confidence: b[0],
            action,
            flags,
            suppressed: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            format_version: b[12],
            rung: Rung::from_u8(b[13]),
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        })
    }
}
