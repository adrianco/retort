//! The ten sensor-metric hazards (DESIGN.md "Hazard coverage") and their flag bits.

use plausibility_core::flags;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    Missing,
    Zeroed,
    Overflow,
    Corrupt,
    OutOfOrder,
    TooRapid,
    Infrequent,
    Delayed,
    Coordination,
    Degradation,
}

pub const ALL: [Hazard; 10] = [
    Hazard::Missing,
    Hazard::Zeroed,
    Hazard::Overflow,
    Hazard::Corrupt,
    Hazard::OutOfOrder,
    Hazard::TooRapid,
    Hazard::Infrequent,
    Hazard::Delayed,
    Hazard::Coordination,
    Hazard::Degradation,
];

impl Hazard {
    pub fn parse(name: &str) -> Result<Hazard, String> {
        ALL.iter()
            .copied()
            .find(|h| h.name() == name)
            .ok_or_else(|| format!("unknown hazard `{name}`"))
    }

    pub fn name(self) -> &'static str {
        match self {
            Hazard::Missing => "missing",
            Hazard::Zeroed => "zeroed",
            Hazard::Overflow => "overflow",
            Hazard::Corrupt => "corrupt",
            Hazard::OutOfOrder => "out_of_order",
            Hazard::TooRapid => "too_rapid",
            Hazard::Infrequent => "infrequent",
            Hazard::Delayed => "delayed",
            Hazard::Coordination => "coordination",
            Hazard::Degradation => "degradation",
        }
    }

    /// The hazard number used in DESIGN.md (1 to 10).
    pub fn number(self) -> u8 {
        ALL.iter().position(|h| *h == self).map_or(0, |p| p as u8 + 1)
    }

    /// The flag bit the filter raises for this hazard.
    pub fn flag(self) -> u16 {
        match self {
            Hazard::Missing => flags::MISSING,
            Hazard::Zeroed => flags::ZEROED,
            Hazard::Overflow => flags::OVERFLOW,
            Hazard::Corrupt => flags::CORRUPT,
            Hazard::OutOfOrder => flags::OUT_OF_ORDER,
            Hazard::TooRapid => flags::TOO_RAPID,
            Hazard::Infrequent => flags::INFREQUENT,
            Hazard::Delayed => flags::DELAYED,
            Hazard::Coordination => flags::COORDINATION,
            Hazard::Degradation => flags::DEGRADATION,
        }
    }

    /// Whether the hot path can detect this hazard on its own (ADR 7, DESIGN.md table).
    /// Hazards 2, 9 and 10 need the cold path; hazard 4 is partly cold and its bounds
    /// part is hot, so it counts as hot here.
    pub fn hot_checkable(self) -> bool {
        !matches!(self, Hazard::Zeroed | Hazard::Coordination | Hazard::Degradation)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_numbers_and_flags_are_consistent() {
        for (i, h) in ALL.iter().enumerate() {
            assert_eq!(Hazard::parse(h.name()).unwrap(), *h);
            assert_eq!(h.number() as usize, i + 1);
            assert_eq!(h.flag() & !flags::HAZARD_MASK, 0);
        }
        assert!(Hazard::parse("nope").is_err());
    }
}
