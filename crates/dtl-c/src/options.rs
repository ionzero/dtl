//! Settings, and what a host can provide for one run.

use crate::{give, take, text};
use dtl::{Engine, Options, Settings, Value};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

type Debug = unsafe extern "C" fn(*mut c_void, *const u8, usize, *const Value);
type Warn = unsafe extern "C" fn(*mut c_void, *const u8, usize);
type Clock = unsafe extern "C" fn(*mut c_void) -> i64;
type Random = unsafe extern "C" fn(*mut c_void, *mut u8, usize);

/// Something of the host's, which only the host's functions look at.
#[derive(Clone, Copy)]
pub(crate) struct HostPointer(pub *mut c_void);

// The core asks for this. A run uses only the thread that it was started on, unless the host
// sets DTL_THREADS. Then dtl.h says that its functions must be safe to call from several.
unsafe impl Sync for HostPointer {}

/// A `dtl_options`.
pub struct HostOptions {
    settings: Settings,
    timezone: Option<String>,
    stop: AtomicBool,
    data: HostPointer,
    debug: Option<(Debug, HostPointer)>,
    warn: Option<(Warn, HostPointer)>,
    clock: Option<(Clock, HostPointer)>,
    random: Option<(Random, HostPointer)>,
}

/// Changes one setting, by its number in the header.
pub(crate) fn set(settings: &mut Settings, setting: i32, value: u64) -> bool {
    let limit = Some(value).filter(|value| *value > 0);
    let size = limit.map(|limit| usize::try_from(limit).unwrap_or(usize::MAX));
    match setting {
        1 => settings.tetchy = value != 0,
        2 => settings.depth = usize::try_from(value).unwrap_or(usize::MAX),
        3 => settings.time_limit = limit.map(Duration::from_millis),
        4 => settings.regex_time_limit = limit.map(Duration::from_millis),
        5 => settings.max_value_size = size,
        6 => settings.max_total_size = size,
        7 => settings.host_cache_size = usize::try_from(value).unwrap_or(usize::MAX),
        8 => settings.threads = usize::try_from(value).unwrap_or(usize::MAX),
        9 => settings.batch_size = usize::try_from(value).unwrap_or(usize::MAX),
        _ => return false,
    }
    true
}

impl HostOptions {
    /// Calls `run` with these options in the form the core uses.
    pub(crate) fn with<T>(&self, run: impl FnOnce(&Options) -> T) -> T {
        let usual = Options::default();
        let debug = |label: &str, value: &Value| {
            if let Some((debug, HostPointer(data))) = self.debug {
                unsafe { debug(data, label.as_ptr(), label.len(), value) }
            }
        };
        let warn = |advice: &str| {
            if let Some((warn, HostPointer(data))) = self.warn {
                unsafe { warn(data, advice.as_ptr(), advice.len()) }
            }
        };
        let clock = || match self.clock {
            Some((clock, HostPointer(data))) => unsafe { clock(data) },
            None => (usual.clock)(),
        };
        let random = |buffer: &mut [u8]| match self.random {
            Some((random, HostPointer(data))) => unsafe {
                random(data, buffer.as_mut_ptr(), buffer.len())
            },
            None => (usual.random)(buffer),
        };
        run(&Options {
            settings: Some(self.settings),
            timezone: self.timezone.as_deref(),
            stop: &|| self.stop.load(Relaxed),
            data: Some(&self.data),
            debug: &debug,
            warn: &warn,
            clock: &clock,
            random: &random,
        })
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_options_new(engine: *const Engine) -> *mut HostOptions {
    let settings = engine.as_ref().map_or_else(Settings::default, |engine| engine.settings);
    give(HostOptions {
        settings,
        timezone: None,
        stop: AtomicBool::new(false),
        data: HostPointer(std::ptr::null_mut()),
        debug: None,
        warn: None,
        clock: None,
        random: None,
    })
}

#[no_mangle]
pub unsafe extern "C" fn dtl_options_free(options: *mut HostOptions) {
    drop(take(options));
}

#[no_mangle]
pub unsafe extern "C" fn dtl_options_set(
    options: *mut HostOptions,
    setting: i32,
    value: u64,
) -> bool {
    options.as_mut().is_some_and(|options| set(&mut options.settings, setting, value))
}

#[no_mangle]
pub unsafe extern "C" fn dtl_options_set_timezone(
    options: *mut HostOptions,
    name: *const u8,
    length: usize,
) -> bool {
    let (Some(options), Some(name)) = (options.as_mut(), text(name, length)) else { return false };
    options.timezone = Some(name.to_string());
    true
}

#[no_mangle]
pub unsafe extern "C" fn dtl_options_set_data(options: *mut HostOptions, data: *mut c_void) {
    if let Some(options) = options.as_mut() {
        options.data = HostPointer(data);
    }
}

// A run may be using the options, so this must not borrow them for itself alone.
#[no_mangle]
pub unsafe extern "C" fn dtl_options_stop(options: *const HostOptions) {
    if let Some(options) = options.as_ref() {
        options.stop.store(true, Relaxed);
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_options_set_debug(
    options: *mut HostOptions,
    debug: Option<Debug>,
    data: *mut c_void,
) {
    if let Some(options) = options.as_mut() {
        options.debug = debug.map(|debug| (debug, HostPointer(data)));
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_options_set_warn(
    options: *mut HostOptions,
    warn: Option<Warn>,
    data: *mut c_void,
) {
    if let Some(options) = options.as_mut() {
        options.warn = warn.map(|warn| (warn, HostPointer(data)));
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_options_set_clock(
    options: *mut HostOptions,
    clock: Option<Clock>,
    data: *mut c_void,
) {
    if let Some(options) = options.as_mut() {
        options.clock = clock.map(|clock| (clock, HostPointer(data)));
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_options_set_random(
    options: *mut HostOptions,
    random: Option<Random>,
    data: *mut c_void,
) {
    if let Some(options) = options.as_mut() {
        options.random = random.map(|random| (random, HostPointer(data)));
    }
}
