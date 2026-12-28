//! Client helpers written in the language of the host.

use crate::options::HostPointer;
use crate::value::KINDS;
use crate::{contain, give, take, text, value};
use dtl::{Context, Engine, Error, Helper, Value};
use std::ffi::c_void;

type Body = unsafe extern "C" fn(*mut c_void, *mut Call, *const *const Value, usize) -> *mut Value;

/// The number of `DTL_ANY` in the header.
const ANY: i32 = 255;

/// A `dtl_call`: one call of a client helper, while it runs.
pub struct Call<'c> {
    name: &'c str,
    context: &'c Context<'c>,
    error: Option<Error>,
}

/// The function a host registered, and the data it wants back.
struct HostHelper {
    name: String,
    body: Body,
    data: *mut c_void,
    free_data: Option<unsafe extern "C" fn(*mut c_void)>,
}

// The header requires helpers to work on any thread.
unsafe impl Send for HostHelper {}
unsafe impl Sync for HostHelper {}

impl Drop for HostHelper {
    fn drop(&mut self) {
        if let Some(free_data) = self.free_data {
            unsafe { free_data(self.data) }
        }
    }
}

impl HostHelper {
    fn call(&self, context: &Context, args: &[Value]) -> Result<Value, Error> {
        let args: Vec<*const Value> = args.iter().map(std::ptr::from_ref).collect();
        let mut call = Call { name: &self.name, context, error: None };
        let result = unsafe {
            // The call is only used while the helper runs, so C cannot see that
            // its lifetime is hidden here.
            let call = std::ptr::from_mut(&mut call).cast();
            take((self.body)(self.data, call, args.as_ptr(), args.len()))
        };
        match call.error {
            Some(error) => Err(error),
            None => Ok(result.unwrap_or_default()),
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_engine_register(
    engine: *mut Engine,
    name: *const u8,
    length: usize,
    kind: i32,
    body: Option<Body>,
    data: *mut c_void,
    free_data: Option<unsafe extern "C" fn(*mut c_void)>,
) -> bool {
    let name = text(name, length).filter(|name| !name.is_empty());
    let known = usize::try_from(kind).ok().and_then(|kind| KINDS.get(kind));
    let (Some(engine), Some(name), Some(body)) = (engine.as_mut(), name, body) else {
        return false;
    };
    if known.is_none() && kind != ANY {
        return false;
    }
    let host = HostHelper { name: name.to_string(), body, data, free_data };
    let run = move |context: &Context, args: &[Value]| host.call(context, args);
    let helper = Helper::new(&[name]);
    engine.register(match known {
        Some(kind) => helper.on(*kind, run),
        None => helper.on_any(run),
    });
    true
}

#[no_mangle]
pub unsafe extern "C" fn dtl_call_data(call: *const Call) -> *mut c_void {
    let data = call.as_ref().and_then(|call| call.context.host_data()?.downcast_ref());
    data.map_or(std::ptr::null_mut(), |HostPointer(data)| *data)
}

#[no_mangle]
pub unsafe extern "C" fn dtl_call_fail(call: *mut Call, message: *const u8, length: usize) {
    let Some(call) = call.as_mut() else { return };
    let message = String::from_utf8_lossy(crate::slice(message, length)).into_owned();
    call.error = Some(Error::Helper { name: call.name.to_string(), message });
}

#[no_mangle]
pub unsafe extern "C" fn dtl_call_transform(
    call: *mut Call,
    input: *const Value,
    transform: *const Value,
) -> *mut Value {
    let Some(call) = call.as_mut() else { return std::ptr::null_mut() };
    let context = call.context;
    match contain(|| context.transform(value(input).clone(), value(transform))) {
        Some(Ok(result)) => give(result),
        failed => {
            let message = "DTL failed unexpectedly. This is a bug in DTL".to_string();
            let bug = Error::Helper { name: call.name.to_string(), message };
            call.error = Some(failed.and_then(Result::err).unwrap_or(bug));
            std::ptr::null_mut()
        }
    }
}
