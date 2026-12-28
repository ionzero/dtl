//! Input that stays with the host (`host_control`).

use crate::engine::run;
use crate::{slice, take, value, Failure, HostOptions};
use dtl::values::host::{Host, Reply, Step};
use dtl::{Engine, Value};
use std::ffi::c_void;
use std::sync::Arc;

/// A `dtl_step`. The key is NULL for a position in a list.
#[repr(C)]
pub struct HostStep {
    key: *const u8,
    key_length: usize,
    index: usize,
}

/// A `dtl_read`: one question to the host, while it answers.
#[derive(Default)]
pub struct Question {
    answer: Option<Reply>,
    error: Option<String>,
}

type Ask = unsafe extern "C" fn(*mut c_void, *mut Question, *const HostStep, usize) -> *mut Value;

struct HostData {
    read: Ask,
    keys: Ask,
    data: *mut c_void,
}

// The host is only asked by the thread that runs the transform, while it runs.
unsafe impl Send for HostData {}
unsafe impl Sync for HostData {}

impl HostData {
    fn ask(&self, ask: Ask, path: &[Step]) -> Result<Reply, String> {
        let step = |step: &Step| match step {
            Step::Index(index) => HostStep { key: std::ptr::null(), key_length: 0, index: *index },
            Step::Key(key) => HostStep { key: key.as_ptr(), key_length: key.len(), index: 0 },
        };
        let path: Vec<HostStep> = path.iter().map(step).collect();
        let mut question = Question::default();
        let value = unsafe { take(ask(self.data, &mut question, path.as_ptr(), path.len())) };
        match question {
            Question { error: Some(message), .. } => Err(message),
            Question { answer: Some(reply), .. } => Ok(reply),
            _ => Ok(Reply::Value(value.unwrap_or_default())),
        }
    }
}

impl Host for HostData {
    fn read(&self, path: &[Step]) -> Result<Reply, String> {
        self.ask(self.read, path)
    }

    fn keys(&self, path: &[Step]) -> Result<Vec<Arc<str>>, String> {
        let Reply::Value(Value::Array(keys)) = self.ask(self.keys, path)? else {
            return Err("the keys of an object must be an array".to_string());
        };
        let text = |key| match key {
            Value::Text(key) => Ok(key),
            _ => Err("the keys of an object must be text".to_string()),
        };
        keys.iter().map(text).collect()
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_apply_host(
    engine: *const Engine,
    read: Option<Ask>,
    keys: Option<Ask>,
    data: *mut c_void,
    transforms: *const Value,
    name: *const u8,
    name_length: usize,
    options: *const HostOptions,
    error: *mut *mut Failure,
) -> *mut Value {
    let (Some(read), Some(keys)) = (read, keys) else {
        let problem = "functions to read the input are needed";
        return crate::fail(error, Failure::new(crate::Code::Argument, problem));
    };
    let host = Arc::new(HostData { read, keys, data });
    run(engine, name, name_length, options, error, |engine, name, options| {
        engine.apply_host(host, value(transforms), name, options)
    })
}

#[no_mangle]
pub unsafe extern "C" fn dtl_read_array(question: *mut Question, length: usize) {
    if let Some(question) = question.as_mut() {
        question.answer = Some(Reply::Array { length });
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_read_object(question: *mut Question) {
    if let Some(question) = question.as_mut() {
        question.answer = Some(Reply::Object);
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_read_fail(question: *mut Question, message: *const u8, length: usize) {
    if let Some(question) = question.as_mut() {
        question.error = Some(String::from_utf8_lossy(slice(message, length)).into_owned());
    }
}
