use plausibility_core::{Config, Core, Sample, Verdict};

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CInput {
    pub series_id: u64,
    pub event_time_ns: i64,
    pub arrival_time_ns: i64,
    pub sequence: u64,
    pub value: f64,
    pub counter: u8,
}

#[no_mangle]
pub extern "C" fn plausibility_core_new(max_series: usize) -> *mut Core {
    Box::into_raw(Box::new(Core::new(Config {
        max_series,
        ..Config::default()
    })))
}
#[no_mangle]
pub unsafe extern "C" fn plausibility_core_free(core: *mut Core) {
    if !core.is_null() {
        drop(Box::from_raw(core));
    }
}
#[no_mangle]
pub unsafe extern "C" fn plausibility_observe_batch(
    core: *mut Core,
    input: *const CInput,
    output: *mut u8,
    len: usize,
) -> usize {
    if core.is_null() || (len != 0 && (input.is_null() || output.is_null())) {
        return 0;
    }
    let c = &mut *core;
    let ins = std::slice::from_raw_parts(input, len);
    let outs = std::slice::from_raw_parts_mut(output, len.saturating_mul(16));
    for (i, x) in ins.iter().enumerate() {
        let v: Verdict = c.observe(Sample {
            series_id: x.series_id,
            event_time_ns: x.event_time_ns,
            arrival_time_ns: x.arrival_time_ns,
            sequence: x.sequence,
            value: x.value,
            is_counter: x.counter != 0,
        });
        outs[i * 16..(i + 1) * 16].copy_from_slice(&v.to_bytes());
    }
    len
}
