//! Describing data by its shape: which fields there are, their types, and an
//! example of each.

use dtl::values::Kind;
use dtl::Value;
use std::fmt::Write;

/// How many items of a list to look at.
const MAX_ITEMS: usize = 1_000;
const MAX_DEPTH: usize = 20;
const MAX_FIELDS: usize = 100;
const MAX_EXAMPLE: usize = 40;

#[derive(Default)]
struct Shape {
    /// How many values were seen here.
    count: usize,
    kinds: Vec<Kind>,
    example: Option<String>,
    /// The lengths of the shortest and longest list.
    lengths: Option<(usize, usize)>,
    fields: Vec<(String, Shape)>,
    items: Option<Box<Shape>>,
}

/// One line for each part of the data.
pub fn describe(value: &Value) -> String {
    let mut shape = Shape::default();
    shape.add(value, 0);
    let mut out = format!("{}\n", shape.summary(1));
    shape.write_inside(1, &mut out);
    out
}

impl Shape {
    fn add(&mut self, value: &Value, depth: usize) {
        self.count += 1;
        let kind = value.kind();
        if !self.kinds.contains(&kind) {
            self.kinds.push(kind);
        }
        if depth > MAX_DEPTH {
            return;
        }
        match value {
            Value::Array(items) => {
                let length = items.len();
                let (least, most) = self.lengths.unwrap_or((length, length));
                self.lengths = Some((least.min(length), most.max(length)));
                for item in items.iter().take(MAX_ITEMS) {
                    self.items.get_or_insert_default().add(&item, depth + 1);
                }
            }
            Value::Object(fields) => {
                for (key, value) in fields.iter() {
                    match self.fields.iter().position(|(known, _)| *known == *key) {
                        Some(at) => self.fields[at].1.add(&value, depth + 1),
                        None if self.fields.len() < MAX_FIELDS => {
                            let mut field = Shape::default();
                            field.add(&value, depth + 1);
                            self.fields.push((key.to_string(), field));
                        }
                        None => {}
                    }
                }
            }
            Value::Undefined | Value::Null => {}
            single => {
                self.example.get_or_insert_with(|| example(single));
            }
        }
    }

    /// The types here, and an example. `total` is how many values there could be.
    fn summary(&self, total: usize) -> String {
        let kinds = self.kinds.iter().map(|kind| match (kind, self.lengths) {
            (Kind::Array, Some((least, most))) if least == most => format!("array of {most}"),
            (Kind::Array, Some((least, most))) => format!("array of {least} to {most}"),
            (kind, _) => kind.to_string(),
        });
        let mut summary = kinds.collect::<Vec<_>>().join(" or ");
        if self.count < total {
            let _ = write!(summary, ", in {} of {total}", self.count);
        }
        if let Some(example) = &self.example {
            let _ = write!(summary, "  {example}");
        }
        summary
    }

    fn write_inside(&self, level: usize, out: &mut String) {
        let indent = "  ".repeat(level);
        let width = self.fields.iter().map(|(key, _)| key.chars().count()).max().unwrap_or(0);
        for (key, field) in &self.fields {
            let _ = writeln!(out, "{indent}{key:width$}  {}", field.summary(self.count));
            field.write_inside(level + 1, out);
        }
        if self.fields.len() == MAX_FIELDS {
            let _ = writeln!(out, "{indent}... and maybe more");
        }
        let Some(items) = &self.items else { return };
        // A list of objects is clear without a line for its items.
        if items.kinds == [Kind::Object] {
            items.write_inside(level, out);
        } else {
            let _ = writeln!(out, "{indent}each: {}", items.summary(items.count));
            items.write_inside(level + 1, out);
        }
    }
}

fn example(value: &Value) -> String {
    let text = dtl::values::to_json(value).unwrap_or_default().to_string();
    if text.chars().count() <= MAX_EXAMPLE {
        return text;
    }
    text.chars().take(MAX_EXAMPLE).chain("...".chars()).collect()
}
