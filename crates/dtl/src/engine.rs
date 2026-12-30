use crate::desk::{Desks, TakenDesk};
use crate::helper::{Helper, Registry};
use crate::run::Run;
use crate::{Error, Options, Settings};
use dtl_syntax::{Checks, Report};
use dtl_values::host::{Host, Source};
use dtl_values::Value;
use jiff::tz::TimeZone;
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

/// Finds how many minutes ahead of UTC a zone is, given its name and a time in
/// milliseconds since 1970. It gives nothing for a zone it does not know.
pub type ZoneLookup = Arc<dyn Fn(&str, i64) -> Option<i64> + Send + Sync>;

/// Runs transforms. One engine can serve many threads at once, and keeps the
/// expressions it has parsed.
pub struct Engine {
    /// Used by every run that does not have its own.
    pub settings: Settings,
    pub(crate) helpers: Registry,
    pub(crate) desks: Desks,
    /// The warnings that were given, so that each is given only once.
    warnings: Mutex<HashSet<String>>,
    pub(crate) timezone: Option<String>,
    /// The time zone of this machine when the engine was made.
    pub(crate) server_zone: TimeZone,
    /// Where to look zones up instead of in the files of this machine.
    pub(crate) zone_lookup: Option<ZoneLookup>,
}

impl Default for Engine {
    fn default() -> Self {
        Engine {
            settings: Settings::default(),
            helpers: Registry::builtin(),
            desks: Desks::default(),
            warnings: Mutex::default(),
            timezone: None,
            server_zone: TimeZone::try_system().unwrap_or(TimeZone::UTC),
            zone_lookup: None,
        }
    }
}

/// The copy remembers no expressions yet.
impl Clone for Engine {
    fn clone(&self) -> Self {
        Engine {
            settings: self.settings,
            helpers: self.helpers.clone(),
            desks: Desks::default(),
            warnings: Mutex::default(),
            timezone: self.timezone.clone(),
            server_zone: self.server_zone.clone(),
            zone_lookup: self.zone_lookup.clone(),
        }
    }
}

impl Engine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a helper. If its name is already known, that helper gains the new
    /// functions: those for the same type are replaced, and the rest stay.
    pub fn register(&mut self, helper: Helper) {
        self.helpers.add(helper);
    }

    /// Replaces the time zones of this machine, for a host that has its own.
    pub fn set_zone_lookup(&mut self, lookup: ZoneLookup) {
        self.zone_lookup = Some(lookup);
    }

    /// Sets the time zone for dates that do not say, such as `America/Denver`.
    /// Without this it is the zone of this machine.
    ///
    /// Fails if `tz_offset()` does not know the zone. A host that has its own
    /// `tz_offset()` should register it first.
    pub fn set_timezone(&mut self, name: &str) -> Result<(), Error> {
        self.worker().check_timezone(name)?;
        self.timezone = Some(name.to_string());
        Ok(())
    }

    /// Every name a helper can be called by, in order.
    pub fn helper_names(&self) -> Vec<&str> {
        self.helpers.names()
    }

    pub fn helper(&self, name: &str) -> Option<&Helper> {
        self.helpers.find(name).map(|helper| &**helper)
    }

    /// Runs a transform on `input`.
    ///
    /// `transforms` is one expression, one transform, or an object of named
    /// transforms that starts at `out`. `name` starts somewhere else, and may
    /// itself be an expression.
    pub fn apply(
        &self,
        input: &Value,
        transforms: &Value,
        name: Option<&str>,
        options: &Options,
    ) -> Result<Value, Error> {
        self.worker().apply(input, transforms, name, options)
    }

    /// Runs a transform on input that stays with the host, which is asked for
    /// each part when it is needed. The result is the same as `apply()` gives for
    /// the same data, and is a complete copy.
    pub fn apply_host(
        &self,
        host: Arc<dyn Host>,
        transforms: &Value,
        name: Option<&str>,
        options: &Options,
    ) -> Result<Value, Error> {
        self.worker().apply_host(host, transforms, name, options)
    }

    /// Starts work that has many runs, on one thread. This is a little faster than calling
    /// `apply()` for each of them, if many threads do so at the same time.
    ///
    /// A worker counts as a thread that is busy, so drop it before you wait for anything.
    pub fn worker(&self) -> Worker<'_> {
        Worker { engine: self, desk: self.desks.take() }
    }

    /// Checks a stored transform without running it. Helpers this engine does
    /// not have are reported as warnings.
    pub fn validate(&self, transform: &serde_json::Value) -> Report {
        let desk = self.desks.take();
        let checks = Checks {
            is_known_helper: &|name| self.helpers.find(name).is_some(),
            regex_problem: &|pattern, flags| match desk.regex(pattern, flags) {
                Err(Error::Regex { problem, .. }) => Some(problem),
                _ => None,
            },
        };
        dtl_syntax::validate(transform, &checks)
    }

    /// Whether this warning is new.
    pub(crate) fn is_new_warning(&self, warning: &str) -> bool {
        let mut warnings = self.warnings.lock().unwrap_or_else(PoisonError::into_inner);
        if warnings.len() >= MAX_WARNINGS {
            warnings.clear();
        }
        warnings.insert(warning.to_string())
    }
}

/// Expressions can be made from data, and must not fill the memory.
const MAX_WARNINGS: usize = 1_000;

/// Runs transforms one after the other, on one thread. See [`Engine::worker`].
pub struct Worker<'e> {
    engine: &'e Engine,
    desk: TakenDesk<'e>,
}

impl Worker<'_> {
    /// As [`Engine::apply`].
    pub fn apply(
        &self,
        input: &Value,
        transforms: &Value,
        name: Option<&str>,
        options: &Options,
    ) -> Result<Value, Error> {
        if let Some(timezone) = options.timezone {
            self.check_timezone(timezone)?;
        }
        Run::new(self.engine, &self.desk, options, input).start(input, transforms, name)
    }

    /// As [`Engine::apply_host`].
    pub fn apply_host(
        &self,
        host: Arc<dyn Host>,
        transforms: &Value,
        name: Option<&str>,
        options: &Options,
    ) -> Result<Value, Error> {
        if let Some(timezone) = options.timezone {
            self.check_timezone(timezone)?;
        }
        let mut run = Run::new(self.engine, &self.desk, options, &Value::Undefined);
        let source = Source::new(host, run.settings.host_cache_size, run.deadline);
        run.source = Some(source.clone());
        let result = run.start(&source.root(), transforms, name);
        // A failure to read comes before any trouble that it caused.
        match source.close() {
            Some(stop) => Err(run.stopped(stop)),
            None => result,
        }
    }

    fn check_timezone(&self, name: &str) -> Result<(), Error> {
        let options = Options::default();
        let look_up = Value::text("(: tz_offset($.) :)");
        let zone = Value::text(name);
        let run = Run::new(self.engine, &self.desk, &options, &zone);
        match run.start(&zone, &look_up, None)? {
            Value::Undefined => Err(Error::UnknownTimezone(name.to_string())),
            _ => Ok(()),
        }
    }
}
