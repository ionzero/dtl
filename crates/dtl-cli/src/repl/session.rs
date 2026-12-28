use super::load::Load;
use crate::transform::from_text;
use dtl::values::Object;
use dtl::{Engine, Error, Options, Settings, Value};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

/// Set by Ctrl-C, to stop the expression that is running.
pub static STOP: AtomicBool = AtomicBool::new(false);

/// How long finding suggestions for the Tab key may take.
const QUICKLY: Duration = Duration::from_millis(100);

/// Everything that `dtlr` remembers.
pub struct Session {
    pub engine: Engine,
    /// What expressions see as `$.`.
    pub input: Value,
    pub loaded: Option<Load>,
    /// What runs when Enter is pressed on an empty line.
    pub transform: Value,
    /// The named transforms that expressions can use.
    pub named: Object,
    pub result: Value,
}

impl Default for Session {
    fn default() -> Self {
        // Limits are for servers. Here, large data is the point.
        let settings =
            Settings { max_value_size: None, max_total_size: None, ..Settings::default() };
        let mut engine = Engine::new();
        engine.settings = settings;
        let mut session = Session {
            engine,
            input: Value::Undefined,
            loaded: None,
            transform: Value::Undefined,
            named: Object::default(),
            result: Value::Undefined,
        };
        session.clear();
        let greeting = [("greeting", "Hello"), ("recipient", "world")];
        let greeting = greeting.map(|(key, word)| (key.into(), Value::text(word)));
        session.input = Value::Object(greeting.into_iter().collect());
        session
    }
}

impl Session {
    pub fn clear(&mut self) {
        self.input = Value::Object(Object::default());
        self.transform = Value::text("(: $. :)");
        self.named = Object::default();
        self.result = Value::Undefined;
    }

    /// Makes something the current transform. The named transforms in an object
    /// can be used by every expression after it.
    pub fn set_transform(&mut self, source: &str) {
        self.transform = from_text(source, false);
        if let Value::Object(named) = &self.transform {
            self.named = named.clone();
        }
    }

    /// Runs the current transform on the input.
    pub fn run(&mut self) -> Result<Value, Error> {
        let options =
            Options { stop: &|| STOP.load(SeqCst), debug: &show_debug, ..Options::default() };
        STOP.store(false, SeqCst);
        let result = self.apply(&self.input, &self.transform, &options)?;
        self.result = result.clone();
        Ok(result)
    }

    fn apply(&self, input: &Value, transform: &Value, options: &Options) -> Result<Value, Error> {
        match transform {
            Value::Text(source) => {
                self.engine.apply(input, &Value::Object(self.named.clone()), Some(source), options)
            }
            transforms => self.engine.apply(input, transforms, None, options),
        }
    }

    /// Runs an expression without changing anything, for help and suggestions.
    /// Anything that goes wrong gives `undefined`.
    pub fn peek(&self, input: &Value, source: &str) -> Value {
        let settings = Settings { time_limit: Some(QUICKLY), ..self.engine.settings };
        let transform = Value::text(format!("(: {source} :)"));
        self.apply(input, &transform, &Options::from(settings)).unwrap_or_default()
    }

    /// The transform as a person would write it.
    pub fn transform_text(&self) -> String {
        match &self.transform {
            Value::Text(text) => {
                dtl::syntax::extract(text).map_or(text.to_string(), |source| source.trim().into())
            }
            transforms => {
                let json = dtl::values::to_json(transforms).unwrap_or_default();
                format!("{json:#}")
            }
        }
    }
}

fn show_debug(label: &str, value: &Value) {
    let shown = dtl::values::to_json(value).map_or("undefined".into(), |json| json.to_string());
    println!("{label}: {shown}");
}
