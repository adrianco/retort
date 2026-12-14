//! Control-hazard flag bits: the ten STPA control-action checks (DESIGN.md,
//! "Control filter"). This is a separate bit space from the observability
//! flags in `plausibility-core`.

pub const NOT_PROVIDED: u16 = 1 << 0;
pub const UNSAFE_ACTION: u16 = 1 << 1;
pub const TOO_EARLY: u16 = 1 << 2;
pub const TOO_LATE: u16 = 1 << 3;
pub const WRONG_SEQUENCE: u16 = 1 << 4;
pub const STOPPED_TOO_SOON: u16 = 1 << 5;
pub const APPLIED_TOO_LONG: u16 = 1 << 6;
pub const CONFLICT: u16 = 1 << 7;
pub const COORDINATION: u16 = 1 << 8;
pub const DEGRADATION: u16 = 1 << 9;
/// Bits 0..=9.
pub const ALL: u16 = 0x03ff;

const NAMES: [(u16, &str); 10] = [
    (NOT_PROVIDED, "not_provided"),
    (UNSAFE_ACTION, "unsafe_action"),
    (TOO_EARLY, "too_early"),
    (TOO_LATE, "too_late"),
    (WRONG_SEQUENCE, "wrong_sequence"),
    (STOPPED_TOO_SOON, "stopped_too_soon"),
    (APPLIED_TOO_LONG, "applied_too_long"),
    (CONFLICT, "conflict"),
    (COORDINATION, "coordination"),
    (DEGRADATION, "degradation"),
];

/// Hazard names set in `flags`, in bit order.
pub fn names(flags: u16) -> Vec<&'static str> {
    NAMES
        .iter()
        .filter(|(bit, _)| flags & bit != 0)
        .map(|(_, n)| *n)
        .collect()
}
