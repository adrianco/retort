//! The ten sensor-metric hazards (DESIGN.md, ADR 2 flag bits) and their paths.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hazard {
    Missing,
    Zeroed,
    Overflowed,
    Corrupted,
    OutOfOrder,
    TooRapid,
    TooInfrequent,
    Delayed,
    Coordination,
    Degradation,
}

impl Hazard {
    pub const ALL: [Hazard; 10] = [
        Hazard::Missing,
        Hazard::Zeroed,
        Hazard::Overflowed,
        Hazard::Corrupted,
        Hazard::OutOfOrder,
        Hazard::TooRapid,
        Hazard::TooInfrequent,
        Hazard::Delayed,
        Hazard::Coordination,
        Hazard::Degradation,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Hazard::Missing => "missing",
            Hazard::Zeroed => "zeroed",
            Hazard::Overflowed => "overflowed",
            Hazard::Corrupted => "corrupted",
            Hazard::OutOfOrder => "out_of_order",
            Hazard::TooRapid => "too_rapid",
            Hazard::TooInfrequent => "too_infrequent",
            Hazard::Delayed => "delayed",
            Hazard::Coordination => "coordination",
            Hazard::Degradation => "degradation",
        }
    }

    /// Hazard number 1 to 10, as in DESIGN.md.
    pub fn number(self) -> u8 {
        Self::ALL.iter().position(|&h| h == self).unwrap() as u8 + 1
    }

    /// The flag bit of this hazard in the verdict (SPEC section 3.1).
    pub fn bit(self) -> u16 {
        1 << (self.number() - 1)
    }

    /// True for hazards the hot path decides; the rest need the cold path.
    pub fn is_hot(self) -> bool {
        !matches!(self, Hazard::Zeroed | Hazard::Coordination | Hazard::Degradation)
    }

    pub fn path(self) -> &'static str {
        if self.is_hot() {
            "hot"
        } else {
            "cold"
        }
    }

    pub fn from_name(s: &str) -> Option<Hazard> {
        Self::ALL.iter().copied().find(|h| h.name() == s)
    }
}

#[cfg(test)]
mod tests {
    use super::Hazard;

    #[test]
    fn bits_follow_flag_layout() {
        assert_eq!(Hazard::Missing.bit(), 1);
        assert_eq!(Hazard::Degradation.bit(), 1 << 9);
        assert_eq!(Hazard::Corrupted.number(), 4);
        let hot = Hazard::ALL.iter().filter(|h| h.is_hot()).count();
        assert_eq!(hot, 7, "seven hot-path hazards");
    }
}
