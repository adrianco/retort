//! Verdict wire format (ADR 0002): 16-byte LE record.
//! Layout: confidence u8 @0, action u8 @1, flags u16 @2, suppressed u32 @4,
//! lag_ms u32 @8, format_version u8 @12 (=1), rung u8 @13, threshold_version u16 @14.
//! Flags: 0 MISSING=1, 1 ZEROED=2, 2 OVERFLOW=4, 3 CORRUPT=8, 4 OUT_OF_ORDER=16,
//! 5 TOO_RAPID=32, 6 INFREQUENT=64, 7 DELAYED=128, 8 COORDINATION=256, 9 DEGRADATION=512,
//! 10 UNCHECKED=1024, 11 SUMMARISED=2048, 12-15 reserved (zero).
//! Penalties: MISSING 40, ZEROED 35, OVERFLOW 35, CORRUPT 30, OUT_OF_ORDER 25,
//! TOO_RAPID 20, INFREQUENT 25, DELAYED 20, COORDINATION 30, DEGRADATION 35,
//! UNCHECKED 0, SUMMARISED 0. Confidence = 255 - sum(penalties), saturating at 0.

pub const FLAG_MISSING: u16 = 1;
pub const FLAG_ZEROED: u16 = 2;
pub const FLAG_OVERFLOW: u16 = 4;
pub const FLAG_CORRUPT: u16 = 8;
pub const FLAG_OUT_OF_ORDER: u16 = 16;
pub const FLAG_TOO_RAPID: u16 = 32;
pub const FLAG_INFREQUENT: u16 = 64;
pub const FLAG_DELAYED: u16 = 128;
pub const FLAG_COORDINATION: u16 = 256;
pub const FLAG_DEGRADATION: u16 = 512;
pub const FLAG_UNCHECKED: u16 = 1024;
pub const FLAG_SUMMARISED: u16 = 2048;
pub const FLAGS_MASK_CHECKABLE: u16 = 0x01FF; // bits 0..=8 (0..=9 inclusive is 0x03FF; see below)
pub const FLAGS_MASK_0_TO_9: u16 = 0x03FF; // bits 0..=9
pub const FORMAT_VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Pass = 0,
    Annotate = 1,
    Dedup = 2,
    Summarise = 3,
    Sample = 4,
}

impl Action {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Pass),
            1 => Some(Self::Annotate),
            2 => Some(Self::Dedup),
            3 => Some(Self::Summarise),
            4 => Some(Self::Sample),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Annotate => "annotate",
            Self::Dedup => "dedup",
            Self::Summarise => "summarise",
            Self::Sample => "sample",
        }
    }
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "pass" => Some(Self::Pass),
            "annotate" => Some(Self::Annotate),
            "dedup" => Some(Self::Dedup),
            "summarise" => Some(Self::Summarise),
            "sample" => Some(Self::Sample),
            _ => None,
        }
    }
}

pub fn penalty(flags: u16) -> u32 {
    let mut p = 0u32;
    if flags & FLAG_MISSING != 0 {
        p += 40;
    }
    if flags & FLAG_ZEROED != 0 {
        p += 35;
    }
    if flags & FLAG_OVERFLOW != 0 {
        p += 35;
    }
    if flags & FLAG_CORRUPT != 0 {
        p += 30;
    }
    if flags & FLAG_OUT_OF_ORDER != 0 {
        p += 25;
    }
    if flags & FLAG_TOO_RAPID != 0 {
        p += 20;
    }
    if flags & FLAG_INFREQUENT != 0 {
        p += 25;
    }
    if flags & FLAG_DELAYED != 0 {
        p += 20;
    }
    if flags & FLAG_COORDINATION != 0 {
        p += 30;
    }
    if flags & FLAG_DEGRADATION != 0 {
        p += 35;
    }
    p // UNCHECKED and SUMMARISED contribute 0
}
pub fn confidence_for_flags(flags: u16) -> u8 {
    255u32.saturating_sub(penalty(flags)) as u8
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verdict {
    pub confidence: u8,
    pub action: Action,
    pub flags: u16,
    pub suppressed: u32,
    pub lag_ms: u32,
    pub rung: u8,
    pub threshold_version: u16,
}
impl Verdict {
    pub fn new(
        action: Action,
        flags: u16,
        suppressed: u32,
        lag_ms: u32,
        rung: u8,
        threshold_version: u16,
    ) -> Self {
        Self {
            confidence: confidence_for_flags(flags),
            action,
            flags,
            suppressed,
            lag_ms,
            rung,
            threshold_version,
        }
    }
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[0] = self.confidence;
        b[1] = self.action as u8;
        b[2..4].copy_from_slice(&self.flags.to_le_bytes());
        b[4..8].copy_from_slice(&self.suppressed.to_le_bytes());
        b[8..12].copy_from_slice(&self.lag_ms.to_le_bytes());
        b[12] = FORMAT_VERSION;
        b[13] = self.rung;
        b[14..16].copy_from_slice(&self.threshold_version.to_le_bytes());
        b
    }
    pub fn from_bytes(b: &[u8; 16]) -> Option<Self> {
        let action = Action::from_u8(b[1])?;
        Some(Self {
            confidence: b[0],
            action,
            flags: u16::from_le_bytes([b[2], b[3]]),
            suppressed: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            rung: b[13],
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout() {
        let v = Verdict::new(Action::Annotate, FLAG_CORRUPT | FLAG_MISSING, 3, 42, 1, 7);
        assert_eq!(v.confidence, 255 - 30 - 40);
        let b = v.to_bytes();
        assert_eq!(b[12], 1);
        assert_eq!(b[1], 1);
        assert_eq!(Verdict::from_bytes(&b), Some(v));
    }
    #[test]
    fn saturates() {
        assert_eq!(confidence_for_flags(0x03FF), 0);
        assert_eq!(confidence_for_flags(FLAG_UNCHECKED | FLAG_SUMMARISED), 255);
    }
}
