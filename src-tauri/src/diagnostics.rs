use serde::Serialize;
use std::sync::Mutex;

#[derive(Clone, Copy)]
struct Timing {
    duration: u64,
    processing: u64,
    latency: u64,
}

static LAST: Mutex<Option<Timing>> = Mutex::new(None);

pub fn measured(samples: usize, elapsed: std::time::Duration, latency: std::time::Duration) {
    if let Ok(mut last) = LAST.lock() {
        *last = Some(Timing {
            duration: samples as u64 / 16,
            processing: elapsed.as_millis() as u64,
            latency: latency.as_millis() as u64,
        });
    }
}

#[repr(C)]
#[derive(Default)]
struct ProcessCounters {
    size: u32,
    faults: u32,
    peak: usize,
    working_set: usize,
    remaining: [usize; 6],
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn K32GetProcessMemoryInfo(process: isize, counters: *mut ProcessCounters, size: u32) -> i32;
}

fn working_set() -> Option<usize> {
    let size = std::mem::size_of::<ProcessCounters>() as u32;
    let mut counters = ProcessCounters {
        size,
        ..Default::default()
    };
    // PROCESS_MEMORY_COUNTERS is two DWORDs followed by eight SIZE_T values.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
    (ok != 0).then_some(counters.working_set)
}

#[derive(Serialize)]
pub struct Metrics {
    mic: Option<&'static str>,
    ram: Option<usize>,
    ms: Option<u64>,
    duration: Option<u64>,
    latency: Option<u64>,
}

#[tauri::command]
pub fn diagnostics(state: tauri::State<'_, crate::microphone::Recorder>) -> Metrics {
    let last = LAST.lock().ok().and_then(|value| *value);
    Metrics {
        mic: state.status(),
        ram: working_set(),
        ms: last.map(|value| value.processing),
        duration: last.map(|value| value.duration),
        latency: last.map(|value| value.latency),
    }
}

#[test]
fn memory_and_latest_success_are_measurable() {
    assert!(working_set().unwrap() > 0);
    measured(
        32_000,
        std::time::Duration::from_millis(650),
        std::time::Duration::from_millis(80),
    );
    let value = LAST.lock().unwrap().unwrap();
    assert_eq!(
        (value.duration, value.processing, value.latency),
        (2000, 650, 80)
    );
}
