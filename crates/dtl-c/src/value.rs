//! Making, reading and freeing values.

use crate::{contain, fail, give, slice, take, text, value, Code, Failure};
use dtl::values::{from_json, to_json, Array, Kind, Number, Object};
use dtl::{Value, MAX_DATA_DEPTH};

// ---- Making and freeing ----

#[no_mangle]
pub extern "C" fn dtl_undefined() -> *mut Value {
    give(Value::Undefined)
}

#[no_mangle]
pub extern "C" fn dtl_null() -> *mut Value {
    give(Value::Null)
}

#[no_mangle]
pub extern "C" fn dtl_boolean(value: bool) -> *mut Value {
    give(value.into())
}

#[no_mangle]
pub extern "C" fn dtl_number_from_int(value: i64) -> *mut Value {
    give(value.into())
}

#[no_mangle]
pub extern "C" fn dtl_number_from_double(value: f64) -> *mut Value {
    give(Number::from_f64(value).into())
}

#[no_mangle]
pub unsafe extern "C" fn dtl_number_from_text(start: *const u8, length: usize) -> *mut Value {
    give(text(start, length).and_then(Number::parse).into())
}

#[no_mangle]
pub unsafe extern "C" fn dtl_text(start: *const u8, length: usize) -> *mut Value {
    text(start, length).map_or(std::ptr::null_mut(), |text| give(Value::text(text)))
}

#[no_mangle]
pub unsafe extern "C" fn dtl_bytes(start: *const u8, length: usize) -> *mut Value {
    give(Value::bytes(slice(start, length)))
}

#[no_mangle]
pub extern "C" fn dtl_array() -> *mut Value {
    give(Value::Array(Array::default()))
}

#[no_mangle]
pub unsafe extern "C" fn dtl_array_push(array: *mut Value, item: *mut Value) -> bool {
    let item = take(item).unwrap_or_default();
    match array.as_mut() {
        Some(Value::Array(items)) if item.depth() < MAX_DATA_DEPTH => {
            items.extend([item]);
            true
        }
        _ => false,
    }
}

#[no_mangle]
pub extern "C" fn dtl_object() -> *mut Value {
    give(Value::Object(Object::default()))
}

#[no_mangle]
pub unsafe extern "C" fn dtl_object_set(
    object: *mut Value,
    key: *const u8,
    key_length: usize,
    field: *mut Value,
) -> bool {
    let field = take(field).unwrap_or_default();
    match (object.as_mut(), text(key, key_length)) {
        (Some(Value::Object(fields)), Some(key)) if field.depth() < MAX_DATA_DEPTH => {
            fields.extend([(key.into(), field)]);
            true
        }
        _ => false,
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_from_json(
    json: *const u8,
    length: usize,
    error: *mut *mut Failure,
) -> *mut Value {
    match serde_json::from_slice(slice(json, length)) {
        Ok(json) => give(from_json(json)),
        Err(problem) => fail(error, Failure::new(Code::Json, problem)),
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_to_json(from: *const Value) -> *mut Value {
    let json = contain(|| to_json(value(from))).flatten();
    give(json.map_or(Value::Undefined, |json| Value::text(json.to_string())))
}

#[no_mangle]
pub unsafe extern "C" fn dtl_value_copy(from: *const Value) -> *mut Value {
    give(value(from).clone())
}

#[no_mangle]
pub unsafe extern "C" fn dtl_value_free(value: *mut Value) {
    drop(take(value));
}

// ---- Reading ----

/// The numbers of `dtl_kind` in the header.
pub(crate) const KINDS: [Kind; 9] = [
    Kind::Undefined,
    Kind::Null,
    Kind::Boolean,
    Kind::Number,
    Kind::Text,
    Kind::Bytes,
    Kind::Array,
    Kind::Object,
    Kind::Regex,
];

#[no_mangle]
pub unsafe extern "C" fn dtl_value_kind(from: *const Value) -> i32 {
    let kind = value(from).kind();
    KINDS.iter().position(|known| *known == kind).unwrap_or(0) as i32
}

#[no_mangle]
pub unsafe extern "C" fn dtl_value_boolean(from: *const Value) -> bool {
    matches!(value(from), Value::Boolean(true))
}

/// Puts a result where C asked for it, if there is one.
unsafe fn put<T>(to: *mut T, result: Option<T>) -> bool {
    match (result, to.is_null()) {
        (Some(result), false) => {
            to.write(result);
            true
        }
        _ => false,
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_value_int(from: *const Value, result: *mut i64) -> bool {
    let number = if let Value::Number(number) = value(from) { Some(number) } else { None };
    put(result, number.filter(|number| number.is_whole()).and_then(|number| number.to_i64()))
}

#[no_mangle]
pub unsafe extern "C" fn dtl_value_double(from: *const Value, result: *mut f64) -> bool {
    let number = if let Value::Number(number) = value(from) { Some(number) } else { None };
    put(result, number.map(|number| number.to_f64()))
}

#[no_mangle]
pub unsafe extern "C" fn dtl_value_number_text(from: *const Value) -> *mut Value {
    give(match value(from) {
        Value::Number(number) => Value::text(number.to_string()),
        _ => Value::Undefined,
    })
}

unsafe fn contents(found: Option<&[u8]>, length: *mut usize) -> *const u8 {
    put(length, Some(found.map_or(0, <[u8]>::len)));
    found.map_or(std::ptr::null(), <[u8]>::as_ptr)
}

#[no_mangle]
pub unsafe extern "C" fn dtl_value_text(from: *const Value, length: *mut usize) -> *const u8 {
    let text = if let Value::Text(text) = value(from) { Some(text.as_bytes()) } else { None };
    contents(text, length)
}

#[no_mangle]
pub unsafe extern "C" fn dtl_value_bytes(from: *const Value, length: *mut usize) -> *const u8 {
    let bytes = if let Value::Bytes(bytes) = value(from) { Some(&**bytes) } else { None };
    contents(bytes, length)
}

#[no_mangle]
pub unsafe extern "C" fn dtl_value_length(from: *const Value) -> usize {
    match value(from) {
        Value::Array(items) => items.len(),
        Value::Object(fields) => fields.len(),
        _ => 0,
    }
}

#[no_mangle]
pub unsafe extern "C" fn dtl_array_get(array: *const Value, index: usize) -> *mut Value {
    let item = if let Value::Array(items) = value(array) { items.get(index) } else { None };
    give(item.unwrap_or_default())
}

#[no_mangle]
pub unsafe extern "C" fn dtl_object_get(
    object: *const Value,
    key: *const u8,
    key_length: usize,
) -> *mut Value {
    let field = match (value(object), text(key, key_length)) {
        (Value::Object(fields), Some(key)) => fields.get(key),
        _ => None,
    };
    give(field.unwrap_or_default())
}

#[no_mangle]
pub unsafe extern "C" fn dtl_object_entry(
    object: *const Value,
    index: usize,
    key: *mut *mut Value,
    field: *mut *mut Value,
) -> bool {
    let entry = if let Value::Object(fields) = value(object) { fields.entry(index) } else { None };
    let Some((name, found)) = entry else { return false };
    if !key.is_null() {
        key.write(give(Value::Text(name)));
    }
    if !field.is_null() {
        field.write(give(found));
    }
    true
}
