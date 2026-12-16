//! The 16-byte verdict record (ADR 2, SPEC.md section 2).

/// Flag bits. Bit `i` (0..=9) is hazard `i + 1`.
pub mod flags {
    pub const MISSING: u16 = 1 << 0; // hazard 1
    pub const ZEROED: u16 = 1 << 1; // hazard 2 (cold)
    pub const OVERFLOW: u16 = 1 << 2; // hazard 3
    pub const CORRUPTED: u16 = 1 << 3; // hazard 4
    pub const OUT_OF_ORDER: u16 = 1 << 4; // hazard 5
    pub const TOO_RAPID: u16 = 1 << 5; // hazard 6
    pub const INFREQUENT: u16 = 1 << 6; // hazard 7
    pub const DELAYED: u16 = 1 << 7; // hazard 8
    pub const COORDINATION: u16 = 1 << 8; // hazard 9 (cold)
    pub const DEGRADATION: u16 = 1 << 9; // hazard 10 (cold)
    pub const UNCHECKED: u16 = 1 << 10;
    pub const SUMMARISED: u16 = 1 << 11;
    /// The ten hazard bits.
    pub const HAZARD_MASK: u16 = 0x03FF;
    /// Bits 12..=15, MUST be zero in format version 1.
    pub const RESERVED_MASK: u16 = 0xF000;

    /// Canonical names, indexed by bit number.
    pub const NAMES: [&str; 12] = [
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
        "unchecked",
        "summarised",
    ];

    /// Flag bit for hazard number 1..=10.
    pub const fn hazard(n: u8) -> u16 {
        1 << (n - 1)
    }
}

pub const FORMAT_VERSION: u8 = 1;

/// Default confidence penalties, indexed by flag bit (SPEC.md 2.3).
pub const DEFAULT_PENALTIES: [u8; 12] = [255, 128, 192, 192, 96, 32, 64, 64, 64, 64, 32, 0];

/// Confidence: 255 minus the saturating sum of the penalties of every set flag.
#[inline]
pub fn confidence(f: u16, penalties: &[u8; 12]) -> u8 {
    let mut c: u8 = 255;
    let mut i = 0;
    while i < 12 {
        if f & (1 << i) != 0 {
            c = c.saturating_sub(penalties[i]);
        }
        i += 1;
    }
    c
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pass = 0,
    Annotate = 1,
    Dedup = 2,
    Summarise = 3,
    Sample = 4,
}

impl Action {
    pub const ALL: [Action; 5] = [Action::Pass, Action::Annotate, Action::Dedup, Action::Summarise, Action::Sample];
    pub fn name(self) -> &'static str {
        ["pass", "annotate", "dedup", "summarise", "sample"][self as usize]
    }
    pub fn from_u8(v: u8) -> Option<Action> {
        Self::ALL.get(v as usize).copied()
    }
    pub fn from_name(s: &str) -> Option<Action> {
        Self::ALL.iter().copied().find(|a| a.name() == s)
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rung {
    Pass = 0,
    Dedup = 1,
    Summarise = 2,
    Sample = 3,
}

impl Rung {
    pub const ALL: [Rung; 4] = [Rung::Pass, Rung::Dedup, Rung::Summarise, Rung::Sample];
    pub fn name(self) -> &'static str {
        ["pass", "dedup", "summarise", "sample"][self as usize]
    }
    pub fn from_u8(v: u8) -> Option<Rung> {
        Self::ALL.get(v as usize).copied()
    }
    pub fn from_name(s: &str) -> Option<Rung> {
        Self::ALL.iter().copied().find(|a| a.name() == s)
    }
}

/// The verdict. Field order here matches the wire order.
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
    BadAction,
    BadRung,
    ReservedFlags,
    UnknownVersion,
}

impl Verdict {
    pub const SIZE: usize = 16;

    /// Encode as the 16-byte little-endian wire record.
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

    pub fn from_bytes(b: &[u8; 16]) -> Result<Verdict, DecodeError> {
        if b[12] != FORMAT_VERSION {
            return Err(DecodeError::UnknownVersion);
        }
        let flags = u16::from_le_bytes([b[2], b[3]]);
        if flags & flags::RESERVED_MASK != 0 {
            return Err(DecodeError::ReservedFlags);
        }
        Ok(Verdict {
            confidence: b[0],
            action: Action::from_u8(b[1]).ok_or(DecodeError::BadAction)?,
            flags,
            suppressed: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            lag_ms: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            format_version: b[12],
            rung: Rung::from_u8(b[13]).ok_or(DecodeError::BadRung)?,
            threshold_version: u16::from_le_bytes([b[14], b[15]]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_layout() {
        let v = Verdict {
            confidence: 200,
            action: Action::Summarise,
            flags: flags::TOO_RAPID | flags::SUMMARISED,
            suppressed: 0x01020304,
            lag_ms: 0xA0B0C0D0,
            format_version: 1,
            rung: Rung::Summarise,
            threshold_version: 0x1234,
        };
        let b = v.to_bytes();
        assert_eq!(b, [200, 3, 0x20, 0x08, 4, 3, 2, 1, 0xD0, 0xC0, 0xB0, 0xA0, 1, 2, 0x34, 0x12]);
        assert_eq!(Verdict::from_bytes(&b).unwrap(), v);
        assert_eq!(core::mem::size_of::<[u8; Verdict::SIZE]>(), 16);
    }

    #[test]
    fn reserved_bits_rejected() {
        let mut b = Verdict {
            confidence: 1,
            action: Action::Pass,
            flags: 0,
            suppressed: 0,
            lag_ms: 0,
            format_version: 1,
            rung: Rung::Pass,
            threshold_version: 0,
        }
        .to_bytes();
        b[3] = 0x10;
        assert_eq!(Verdict::from_bytes(&b), Err(DecodeError::ReservedFlags));
        b[3] = 0;
        b[12] = 2;
        assert_eq!(Verdict::from_bytes(&b), Err(DecodeError::UnknownVersion));
    }

    #[test]
    fn confidence_saturates() {
        let p = DEFAULT_PENALTIES;
        assert_eq!(confidence(0, &p), 255);
        assert_eq!(confidence(flags::SUMMARISED, &p), 255);
        assert_eq!(confidence(flags::DELAYED, &p), 191);
        assert_eq!(confidence(flags::MISSING, &p), 0);
        assert_eq!(confidence(flags::OVERFLOW | flags::CORRUPTED, &p), 0);
        assert_eq!(confidence(flags::TOO_RAPID | flags::UNCHECKED, &p), 191);
    }
}
