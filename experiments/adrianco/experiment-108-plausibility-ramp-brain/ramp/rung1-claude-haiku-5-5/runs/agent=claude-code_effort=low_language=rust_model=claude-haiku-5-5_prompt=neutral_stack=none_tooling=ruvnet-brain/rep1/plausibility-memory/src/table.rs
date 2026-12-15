//! Versioned, immutable threshold table published to the hot path (ADR 8).

use plausibility_core::flag;
use std::collections::HashMap;

/// Immutable once published. The hot path reads it through an atomic swap.
#[derive(Clone, Debug, PartialEq)]
pub struct ThresholdTable {
    pub version: u16,
    /// Cold hazard flags per series (ZEROED, COORDINATION, CORRUPTED, DEGRADATION).
    pub cold_flags: HashMap<u64, u16>,
    /// Stream-time deadline after which cold results are no longer valid.
    pub cold_valid_until_ns: i64,
}

/// What a cold result contributes to a verdict for one series at one time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColdOutcome {
    /// Cold hazard bits to OR into the verdict.
    pub flags: u16,
    /// True when no valid cold result covers this series: the cold hazards are UNCHECKED
    /// (never passed), per R19 and ADR 7/8.
    pub unchecked: bool,
}

/// Mask of the hazard bits only the cold path sets.
pub const COLD_MASK: u16 = flag::ZEROED | flag::COORDINATION | flag::DEGRADATION | flag::CORRUPTED;

/// Evaluate the cold view for a series. Missing table or expired validity is UNCHECKED.
pub fn cold_outcome(table: Option<&ThresholdTable>, series: u64, now_ns: i64) -> ColdOutcome {
    match table {
        Some(t) if now_ns <= t.cold_valid_until_ns => ColdOutcome {
            flags: t.cold_flags.get(&series).copied().unwrap_or(0) & COLD_MASK,
            unchecked: false,
        },
        _ => ColdOutcome { flags: 0, unchecked: true },
    }
}
