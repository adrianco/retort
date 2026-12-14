//! The 16-byte verdict wire format (SPEC.md section 1, ADR 2).

/// Format version written into every verdict.
pub const FORMAT_VERSION: u8 = 1;

/// A verdict attached to one record.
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
    /// Size of the wire record in bytes.
    pub const SIZE: usize = 16;

    /// Encode as the 16-byte little-endian wire record.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let mut b = [0u8; Self::SIZE];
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

    /// Decode from the 16-byte little-endian wire record.
    pub fn from_bytes(b: &[u8; Self::SIZE]) -> Verdict {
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

    /// Lowercase hex of the wire record (32 digits). Used by the golden corpus.
    pub fn to_hex(&self) -> String {
        self.to_bytes().iter().map(|b| format!("{b:02x}")).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_layout_matches_spec() {
        let v = Verdict {
            confidence: 0x11,
            action: 0x22,
            flags: 0x4433,
            suppressed: 0x8877_6655,
            lag_ms: 0xccbb_aa99,
            format_version: 1,
            rung: 3,
            threshold_version: 0x0201,
        };
        assert_eq!(
            v.to_bytes(),
            [
                0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0x01, 0x03,
                0x01, 0x02
            ]
        );
        assert_eq!(Verdict::from_bytes(&v.to_bytes()), v);
        assert_eq!(Verdict::SIZE, 16);
    }
}
