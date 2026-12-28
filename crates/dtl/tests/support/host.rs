//! A host that keeps its data, for tests of `host_control`.

use dtl::values::host::{Host, Reply, Step};
use dtl::Value;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::Arc;

pub struct TestHost {
    pub data: Value,
    /// Give anything inside this many levels whole, instead of piece by piece.
    pub whole_below: usize,
    /// The number of the question that fails, if any.
    pub fail_at: usize,
    pub questions: AtomicUsize,
}

impl TestHost {
    pub fn new(data: &Value) -> Self {
        let questions = AtomicUsize::new(0);
        TestHost { data: data.clone(), whole_below: usize::MAX, fail_at: 0, questions }
    }

    fn find(&self, path: &[Step]) -> Result<Value, String> {
        if self.questions.fetch_add(1, SeqCst) + 1 == self.fail_at {
            return Err("connection lost".to_string());
        }
        Ok(path.iter().fold(self.data.clone(), |value, step| match (value, step) {
            (Value::Array(items), Step::Index(index)) => items.get(*index).unwrap_or_default(),
            (Value::Object(fields), Step::Key(key)) => fields.get(key).unwrap_or_default(),
            (value, step) => panic!("asked for {step:?} in {value:?}"),
        }))
    }
}

impl Host for TestHost {
    fn read(&self, path: &[Step]) -> Result<Reply, String> {
        Ok(match self.find(path)? {
            whole if path.len() > self.whole_below => Reply::Value(whole),
            Value::Array(items) => Reply::Array { length: items.len() },
            Value::Object(_) => Reply::Object,
            value => Reply::Value(value),
        })
    }

    fn keys(&self, path: &[Step]) -> Result<Vec<Arc<str>>, String> {
        match self.find(path)? {
            Value::Object(fields) => Ok(fields.keys().collect()),
            value => panic!("asked for the keys of {value:?}"),
        }
    }
}
