use crate::desk::Desk;
use crate::{Engine, Error, Options, Settings};
use dtl_values::host::{Source, Stop};
use dtl_values::{Coercer, Value};
use std::any::Any;
use std::cell::Cell;
use std::sync::Arc;
use std::time::Instant;

/// One call to `apply()`.
pub(crate) struct Run<'e> {
    pub engine: &'e Engine,
    pub desk: &'e Desk,
    pub options: &'e Options<'e>,
    pub settings: Settings,
    pub input_size: usize,
    /// The input, if it stays with the host.
    pub source: Option<Arc<Source>>,
    /// How many transforms are running inside each other.
    pub depth: Cell<usize>,
    /// When to give up, if there is a limit.
    pub deadline: Option<Instant>,
}

/// The values that `@` names. They are not an object yet, because few expressions use
/// them, and making one for every item of a list would take most of the time.
pub(crate) type Internal = Vec<(&'static str, Value)>;

/// What an expression can see: `$`, `@` and the transforms it can name.
#[derive(Clone)]
pub(crate) struct Scope {
    pub input: Value,
    pub internal: Internal,
    pub transforms: Value,
}

/// What an expression or helper needs to do its work.
#[derive(Clone, Copy)]
pub struct Context<'r> {
    pub(crate) run: &'r Run<'r>,
    pub(crate) scope: &'r Scope,
    /// How many arguments the call of the current helper has.
    pub(crate) given: usize,
}

impl<'e> Run<'e> {
    pub fn new(
        engine: &'e Engine,
        desk: &'e Desk,
        options: &'e Options<'e>,
        input: &Value,
    ) -> Self {
        let settings = options.settings.unwrap_or(engine.settings);
        let deadline = settings.time_limit.and_then(|limit| Instant::now().checked_add(limit));
        let input_size = input.size();
        let depth = Cell::new(0);
        Run { engine, desk, options, settings, input_size, source: None, depth, deadline }
    }

    /// The size of the input, which the limits on size make room for. If it stays
    /// with the host, this is how much of it has been read.
    pub fn input_size(&self) -> usize {
        self.source.as_ref().map_or(self.input_size, |source| source.bytes_read())
    }

    /// Stops the run if its time is up, if the host asked for that, or if the
    /// host could not read something.
    /// Anything that could go on for long calls this as it goes.
    pub fn check_running(&self) -> Result<(), Error> {
        if let Some(stop) = self.source.as_ref().and_then(|source| source.stopped()) {
            return Err(self.stopped(stop));
        }
        if (self.options.stop)() {
            return Err(Error::Stopped);
        }
        match self.deadline {
            Some(deadline) if Instant::now() >= deadline => Err(self.out_of_time()),
            _ => Ok(()),
        }
    }

    /// The error for whatever stopped the host's data from being read.
    pub fn stopped(&self, stop: Stop) -> Error {
        match stop {
            Stop::Failed(message) => Error::Host { message },
            Stop::TooDeep { limit } => Error::TooDeep { limit },
            Stop::OutOfTime => self.out_of_time(),
            Stop::Finished => Error::Host { message: "the run is over".to_string() },
        }
    }

    pub fn out_of_time(&self) -> Error {
        Error::TimeLimit { limit: self.settings.time_limit.unwrap_or_default() }
    }

    /// Gives the host some advice, if it has not had it already.
    pub fn warn(&self, advice: &str) {
        if self.engine.is_new_warning(advice) {
            (self.options.warn)(advice);
        }
    }

    /// The time zone the host chose, if it did.
    pub fn timezone(&self) -> Option<&str> {
        self.options.timezone.or(self.engine.timezone.as_deref())
    }
}

impl Context<'_> {
    /// Converts values, following tetchy mode if it is on.
    pub fn coercer(&self) -> Coercer {
        Coercer { tetchy: self.run.settings.tetchy }
    }

    /// The input the current expression sees as `$.`. In an expression for each item of a
    /// list, this has only what the expression itself uses.
    pub fn input(&self) -> &Value {
        &self.scope.input
    }

    /// How many arguments the expression gave to the current helper. The helper
    /// gets at least one, which is undefined if this is 0.
    pub fn argument_count(&self) -> usize {
        self.given
    }

    /// What the host gave to this run for its helpers.
    pub fn host_data(&self) -> Option<&dyn Any> {
        self.run.options.data.map(|data| data as &dyn Any)
    }

    /// Runs a transform that was given to a helper: expression text, the name
    /// of another transform, or the transform itself.
    pub fn transform(&self, input: Value, transform: &Value) -> Result<Value, Error> {
        self.transform_with(input, transform, None)
    }

    /// As [`Context::transform`], but `name` can be that of a transform inside
    /// `transform`.
    pub(crate) fn transform_with(
        &self,
        input: Value,
        transform: &Value,
        name: Option<&str>,
    ) -> Result<Value, Error> {
        let transforms = self.scope.transforms.clone();
        let scope = Scope { input, internal: Internal::new(), transforms };
        self.run.transform(scope, transform, name)
    }

    /// A transform that expressions can use by name, before it is run.
    pub fn named(&self, name: &str) -> Value {
        match &self.scope.transforms {
            Value::Object(named) => named.get(name).unwrap_or_default(),
            _ => Value::Undefined,
        }
    }

    pub fn debug(&self, label: &str, value: &Value) {
        (self.run.options.debug)(label, value);
    }
}
