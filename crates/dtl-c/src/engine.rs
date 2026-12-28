//! The engine, and running and checking transforms.

use crate::options::set;
use crate::{contain, fail, give, take, text, value, Code, Failure, HostOptions};
use dtl::values::{from_json, to_json};
use dtl::{Engine, Error, Options, Value};

#[no_mangle]
pub extern "C" fn dtl_engine_new() -> *mut Engine {
    contain(|| give(Engine::new())).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn dtl_engine_free(engine: *mut Engine) {
    drop(take(engine));
}

#[no_mangle]
pub unsafe extern "C" fn dtl_engine_set(engine: *mut Engine, setting: i32, value: u64) -> bool {
    engine.as_mut().is_some_and(|engine| set(&mut engine.settings, setting, value))
}

#[no_mangle]
pub unsafe extern "C" fn dtl_engine_set_timezone(
    engine: *mut Engine,
    name: *const u8,
    length: usize,
) -> *mut Failure {
    let (Some(engine), Some(name)) = (engine.as_mut(), text(name, length)) else {
        return give(Failure::new(Code::Argument, "an engine and a name in UTF-8 are needed"));
    };
    match contain(|| engine.set_timezone(name)) {
        Some(Ok(())) => std::ptr::null_mut(),
        Some(Err(error)) => give(error.into()),
        None => give(panicked()),
    }
}

fn panicked() -> Failure {
    Failure::new(Code::Internal, "DTL failed unexpectedly. This is a bug in DTL")
}

#[no_mangle]
pub unsafe extern "C" fn dtl_apply(
    engine: *const Engine,
    input: *const Value,
    transforms: *const Value,
    name: *const u8,
    name_length: usize,
    options: *const HostOptions,
    error: *mut *mut Failure,
) -> *mut Value {
    run(engine, name, name_length, options, error, |engine, name, options| {
        engine.apply(value(input), value(transforms), name, options)
    })
}

/// Checks what C gave, calls `apply`, and hands over what comes of it.
pub(crate) unsafe fn run(
    engine: *const Engine,
    name: *const u8,
    name_length: usize,
    options: *const HostOptions,
    error: *mut *mut Failure,
    apply: impl FnOnce(&Engine, Option<&str>, &Options) -> Result<Value, Error>,
) -> *mut Value {
    let Some(engine) = engine.as_ref() else {
        return fail(error, Failure::new(Code::Argument, "an engine is needed"));
    };
    let name = if name.is_null() { Some(None) } else { text(name, name_length).map(Some) };
    let Some(name) = name else {
        return fail(error, Failure::new(Code::Argument, "the name is not UTF-8"));
    };
    let result = contain(|| match options.as_ref() {
        Some(options) => options.with(|options| apply(engine, name, options)),
        None => apply(engine, name, &Options::default()),
    });
    match result {
        Some(Ok(result)) => give(result),
        Some(Err(problem)) => fail(error, problem.into()),
        None => fail(error, panicked()),
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_validate(
    engine: *const Engine,
    transform: *const Value,
) -> *mut Value {
    let Some(engine) = engine.as_ref() else { return std::ptr::null_mut() };
    let report = contain(|| {
        let transform = to_json(value(transform)).unwrap_or_default();
        serde_json::to_value(engine.validate(&transform)).ok().map(from_json)
    });
    report.flatten().map_or(std::ptr::null_mut(), give)
}
