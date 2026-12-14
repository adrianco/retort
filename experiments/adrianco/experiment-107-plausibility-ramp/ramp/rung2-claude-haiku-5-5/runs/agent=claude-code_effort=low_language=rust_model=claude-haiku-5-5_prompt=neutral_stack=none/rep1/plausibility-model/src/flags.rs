//! Model-hazard flag bits (DESIGN.md "Model filter", ADR 15).

/// Expected effect and observed change disagree beyond tolerance.
pub const MISMATCH: u16 = 1 << 0;
/// A contract signal is absent or below its minimum confidence.
pub const MISSING_INPUTS: u16 = 1 << 1;
/// The system changed for a target the controller acts on, and the model did not.
pub const MISSING_UPDATES: u16 = 1 << 2;
/// The controller's version changed faster than its effects can be seen.
pub const TOO_RAPID: u16 = 1 << 3;
/// Too many system changes since the model was last revised.
pub const TOO_INFREQUENT: u16 = 1 << 4;
/// The controller's last read lags the system by more than its time constant.
pub const DELAYED: u16 = 1 << 5;
/// Controllers sharing a target run different versions.
pub const COORDINATION: u16 = 1 << 6;
/// Prediction error trends upward (CUSUM alarm).
pub const DEGRADATION: u16 = 1 << 7;
pub const ALL: u16 = 0x00ff;

const NAMES: [(u16, &str); 8] = [
    (MISMATCH, "mismatch"),
    (MISSING_INPUTS, "missing_inputs"),
    (MISSING_UPDATES, "missing_updates"),
    (TOO_RAPID, "too_rapid"),
    (TOO_INFREQUENT, "too_infrequent"),
    (DELAYED, "delayed"),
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
