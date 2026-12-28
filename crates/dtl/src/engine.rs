use crate::cache::Cache;
use crate::helper::{Helper, Registry};
use crate::regex::Compiled;
use crate::run::Run;
use crate::{Error, Options, Settings};
use dtl_syntax::{Checks, Expr, Report};
use dtl_values::host::{Host, Source};
use dtl_values::Value;
use jiff::tz::TimeZone;
use std::sync::Arc;

/// Finds how many minutes ahead of UTC a zone is, given its name and a time in
/// milliseconds since 1970. It gives nothing for a zone it does not know.
pub type ZoneLookup = Arc<dyn Fn(&str, i64) -> Option<i64> + Send + Sync>;

/// Runs transforms. One engine can serve many threads at once, and keeps the
/// expressions it has parsed.
pub struct Engine {
    /// Used by every run that does not have its own.
    pub settings: Settings,
    pub(crate) helpers: Registry,
    expressions: Cache<Arc<Expr>>,
    regexes: Cache<Arc<Compiled>>,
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
            expressions: Cache::new(),
            regexes: Cache::new(),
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
            expressions: Cache::new(),
            regexes: Cache::new(),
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
        self.check_timezone(name)?;
        self.timezone = Some(name.to_string());
        Ok(())
    }

    fn check_timezone(&self, name: &str) -> Result<(), Error> {
        let options = Options::default();
        let look_up = Value::text("(: tz_offset($.) :)");
        let name_value = Value::text(name);
        match Run::new(self, &options, &name_value).start(&name_value, &look_up, None)? {
            Value::Undefined => Err(Error::UnknownTimezone(name.to_string())),
            _ => Ok(()),
        }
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
        if let Some(timezone) = options.timezone {
            self.check_timezone(timezone)?;
        }
        Run::new(self, options, input).start(input, transforms, name)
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
        if let Some(timezone) = options.timezone {
            self.check_timezone(timezone)?;
        }
        let mut run = Run::new(self, options, &Value::Undefined);
        let source = Source::new(host, run.settings.host_cache_size, run.deadline);
        run.source = Some(source.clone());
        let result = run.start(&source.root(), transforms, name);
        // A failure to read comes before any trouble that it caused.
        match source.close() {
            Some(stop) => Err(run.stopped(stop)),
            None => result,
        }
    }

    /// Checks a stored transform without running it. Helpers this engine does
    /// not have are reported as warnings.
    pub fn validate(&self, transform: &serde_json::Value) -> Report {
        let checks = Checks {
            is_known_helper: &|name| self.helpers.find(name).is_some(),
            regex_problem: &|pattern, flags| match self.regex(pattern, flags) {
                Err(Error::Regex { problem, .. }) => Some(problem),
                _ => None,
            },
        };
        dtl_syntax::validate(transform, &checks)
    }

    pub(crate) fn parse(&self, source: &str) -> Result<Arc<Expr>, Error> {
        self.expressions.get_or_make(source, || {
            dtl_syntax::parse(source)
                .map(Arc::new)
                .map_err(|problem| Error::Parse { expression: source.to_string(), problem })
        })
    }

    pub(crate) fn regex(&self, pattern: &str, flags: &str) -> Result<Arc<Compiled>, Error> {
        let key = format!("{flags}/{pattern}");
        self.regexes.get_or_make(&key, || Compiled::new(pattern, flags).map(Arc::new))
    }
}
