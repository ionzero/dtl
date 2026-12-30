//! What to do with each record: the transforms, and everything that they need.

use crate::args::Args;
use crate::failure::{unreadable, usage, Failure};
use crate::input::Record;
use crate::plan::{plan, Format, Plan};
use crate::transform;
use dtl::values::Object;
use dtl::{Engine, Options, Settings, Value, Worker};

/// Several threads can work on one job at the same time, each with a [`Hand`].
pub struct Job {
    pub plan: Plan,
    pub args: Args,
    pub engine: Engine,
    transforms: Value,
    /// The transform to start with.
    name: String,
}

impl Job {
    pub fn new(plan: Plan, args: Args) -> Result<Self, Failure> {
        let (transforms, name) = transforms(&args)?;
        let mut engine = Engine::new();
        let usual = Settings::default();
        engine.settings = Settings {
            // The limits on size protect servers. Here, large files are what the tool is for.
            max_value_size: None,
            max_total_size: None,
            threads: args.threads.unwrap_or(usual.threads),
            batch_size: args.batch_size.unwrap_or(usual.batch_size),
            ..usual
        };
        Ok(Job { plan, args, engine, transforms, name })
    }

    /// For one thread that starts to work. Drop it before the thread waits for anything.
    pub fn hand(&self) -> Hand<'_> {
        // Each record uses the transforms. If threads shared them, they would wait for each
        // other to count who uses them, so each has its own copy.
        let transforms = match &self.transforms {
            Value::Object(named) => Value::Object(named.iter().collect()),
            other => other.clone(),
        };
        Hand { job: self, worker: self.engine.worker(), transforms }
    }

    pub fn unreadable(&self, error: &str) -> Failure {
        let source = self.args.input.as_deref().filter(|file| *file != "-");
        let source = source.unwrap_or("standard input");
        let hint = "\nIf it is not JSON, use -I to say what kind of file it is.";
        let hint = if self.plan.input_is_guess { hint } else { "" };
        unreadable(format!("cannot read {source}: {error}{hint}"))
    }
}

/// One thread that works on a job.
pub struct Hand<'j> {
    job: &'j Job,
    worker: Worker<'j>,
    transforms: Value,
}

impl Hand<'_> {
    /// Transforms one record. `number` counts from 1.
    pub fn transform(&self, number: usize, record: Record) -> Result<Value, Failure> {
        let record = record.read(&self.job.plan);
        let record = record.map_err(|error| self.job.unreadable(&error))?;
        let options = Options { debug: &show_debug, warn: &show_warning, ..Options::default() };
        let name = Some(&*self.job.name);
        let result = self.worker.apply(&record, &self.transforms, name, &options);
        result.map_err(|error| {
            let place = if number > 1 { format!("record {number}: ") } else { String::new() };
            usage(format!("{place}{error}"))
        })
    }
}

fn show_debug(label: &str, value: &Value) {
    let shown = dtl::values::to_json(value).map_or("undefined".into(), |json| json.to_string());
    eprintln!("{label}: {shown}");
}

fn show_warning(advice: &str) {
    eprintln!("dtl: warning: {advice}");
}

/// The transforms to use, and the name of the one to start with.
fn transforms(args: &Args) -> Result<(Value, String), Failure> {
    let transforms = match (&args.transform_file, &args.execute) {
        (Some(file), _) => transform::from_file(file, args.strict_json)?,
        (None, Some(source)) => transform::from_text(source, args.strict_json),
        // Plain text goes through unchanged, and `$0` is the whole line.
        (None, None) => {
            let to_text = plan(args, false);
            let is_unix = |format| format == Format::Unix;
            let is_text = is_unix(to_text.input) && is_unix(to_text.output);
            Value::text(if is_text { "(: $0 :)" } else { "(: $. :)" })
        }
    };
    let mut transforms = match transforms {
        Value::Object(named) => named,
        single => [("out".into(), single)].into_iter().collect::<Object>(),
    };
    let name = args.transform.as_deref().unwrap_or("out");
    if transforms.get(name).is_none() {
        return Err(usage(format!("there is no transform named {name}")));
    }
    if !args.apply_to_array {
        return Ok((Value::Object(transforms), name.to_string()));
    }
    // With `-a` this one comes first, and runs the other one on each item.
    let each = "apply_to_array";
    let source = Value::text(format!("(: map($. '(: $item -> `{name}` :)') :)"));
    transforms.extend([(each.into(), source)]);
    Ok((Value::Object(transforms), each.to_string()))
}
