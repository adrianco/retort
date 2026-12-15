//! C interface. Pointers passed to these functions must be valid for their
//! declared lengths, and a core must not be accessed concurrently.
use plausibility_core::{Config, Core, Sample, Verdict};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CSample {
    pub series: u64,
    pub event_ns: i64,
    pub arrival_ns: i64,
    pub sequence: u64,
    pub value: f64,
}

#[no_mangle]
pub extern "C" fn plausibility_new(max_series: usize) -> *mut Core {
    Box::into_raw(Box::new(Core::new(max_series, Config::default())))
}

/// # Safety
/// `core` must be null or a pointer returned by `plausibility_new` exactly once.
#[no_mangle]
pub unsafe extern "C" fn plausibility_free(core: *mut Core) {
    if !core.is_null() {
        drop(Box::from_raw(core));
    }
}

/// # Safety
/// `core` must be a live, exclusively borrowed core; input and output must
/// point to non-overlapping arrays of at least `len` elements.
#[no_mangle]
pub unsafe extern "C" fn plausibility_observe_batch(
    core: *mut Core,
    input: *const CSample,
    output: *mut Verdict,
    len: usize,
) -> bool {
    if core.is_null() || (len != 0 && (input.is_null() || output.is_null())) {
        return false;
    }
    let core = &mut *core;
    for i in 0..len {
        let s = *input.add(i);
        output.add(i).write(core.observe(Sample {
            series: s.series,
            event_ns: s.event_ns,
            arrival_ns: s.arrival_ns,
            sequence: s.sequence,
            value: s.value,
        }));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn batch() {
        unsafe {
            let core = plausibility_new(1);
            let input = [CSample {
                series: 1,
                event_ns: 0,
                arrival_ns: 0,
                sequence: 0,
                value: 1.0,
            }];
            let mut output = [Verdict::new(0, 0, 0, 0)];
            assert!(plausibility_observe_batch(
                core,
                input.as_ptr(),
                output.as_mut_ptr(),
                1
            ));
            assert_ne!(output[0].flags & plausibility_core::UNCHECKED, 0);
            plausibility_free(core);
        }
    }
}
