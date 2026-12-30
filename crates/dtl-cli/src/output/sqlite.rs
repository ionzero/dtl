//! Adding rows to a table in an SQLite database. All the rows are added, or none.

use super::csv::find;
use super::{cell, Results};
use crate::input::sqlite::quoted;
use dtl::Value;
use rusqlite::types::Value as Cell;
use rusqlite::{params_from_iter, Connection};
use std::io;
use std::path::Path;

pub struct Table {
    /// Taken out when it is time to close it.
    connection: Option<Connection>,
    file: String,
    name: String,
    /// The columns to fill. Without these, the fields of each object say it.
    columns: Option<Vec<String>>,
    /// The rows for a table that is not there yet, because its columns depend on all of
    /// them.
    waiting: Option<Vec<Value>>,
    /// How many rows there were, to say which one is wrong.
    count: usize,
    file_is_new: bool,
    is_complete: bool,
}

impl Table {
    pub fn open(file: &str, name: &str, columns: Option<Vec<String>>) -> io::Result<Self> {
        let file_is_new = !Path::new(file).exists();
        let connection = Connection::open(file).map_err(io::Error::other)?;
        let mut table = Table {
            connection: Some(connection),
            file: file.to_string(),
            name: name.to_string(),
            columns,
            waiting: None,
            count: 0,
            file_is_new,
            is_complete: false,
        };
        table.start().map_err(|error| table.explain(error))?;
        Ok(table)
    }

    fn connection(&self) -> &Connection {
        self.connection.as_ref().expect("it is open until the end")
    }

    fn start(&mut self) -> rusqlite::Result<()> {
        // Nothing is in the file until finish() ends this.
        self.connection().execute_batch("BEGIN IMMEDIATE")?;
        let exists = self.connection().query_row(
            "SELECT count(*) FROM sqlite_schema
             WHERE type IN ('table', 'view') AND name = ? COLLATE NOCASE",
            [&self.name],
            |row| row.get::<_, i64>(0),
        )? > 0;
        match &self.columns {
            _ if exists => Ok(()),
            Some(columns) => self.create(columns),
            None => {
                self.waiting = Some(Vec::new());
                Ok(())
            }
        }
    }

    /// The columns have no types, so SQLite keeps each value as it is.
    fn create(&self, columns: &[String]) -> rusqlite::Result<()> {
        let columns = list(columns.iter().map(|name| quoted(name)));
        self.connection().execute_batch(&format!("CREATE TABLE {} ({columns})", quoted(&self.name)))
    }

    /// Adds one row. A field that is undefined gets the default of its column.
    fn insert(&self, row: &Value) -> Result<(), String> {
        let (names, values): (Vec<String>, Vec<Value>) = match (row, &self.columns) {
            (Value::Object(_), Some(columns)) => {
                columns.iter().map(|name| (name.clone(), find(row, name))).unzip()
            }
            (Value::Object(fields), None) => {
                fields.iter().map(|(name, value)| (name.to_string(), value)).unzip()
            }
            (Value::Array(items), Some(columns)) => {
                if items.len() > columns.len() {
                    let (found, known) = (items.len(), columns.len());
                    return Err(format!("it has {found} values for {known} columns"));
                }
                columns.iter().cloned().zip(items.iter()).unzip()
            }
            (Value::Array(items), None) => return self.insert_in_order(items.iter()),
            (other, _) => return Err(not_a_row(other)),
        };
        let is_there = |(_, value): &(String, Value)| !matches!(value, Value::Undefined);
        let (names, values): (Vec<_>, Vec<_>) =
            names.into_iter().zip(values).filter(is_there).unzip();
        if names.is_empty() {
            return self.run("DEFAULT VALUES", Vec::new());
        }
        let places = list(names.iter().map(|_| "?".to_string()));
        let columns = list(names.iter().map(|name| quoted(name)));
        self.run(&format!("({columns}) VALUES ({places})"), values)
    }

    /// Adds a list to a table that has as many columns.
    fn insert_in_order(&self, items: impl Iterator<Item = Value>) -> Result<(), String> {
        let values: Vec<Value> = items.collect();
        let places = list(values.iter().map(|_| "?".to_string()));
        self.run(&format!("VALUES ({places})"), values)
    }

    fn run(&self, what: &str, values: Vec<Value>) -> Result<(), String> {
        let query = format!("INSERT INTO {} {what}", quoted(&self.name));
        // The rows are usually alike, so this is prepared once.
        let mut statement =
            self.connection().prepare_cached(&query).map_err(|error| error.to_string())?;
        let values = values.iter().map(stored);
        statement.execute(params_from_iter(values)).map_err(|error| error.to_string())?;
        Ok(())
    }

    /// Makes the table for the rows that waited, with a column for each field in them.
    fn create_for(&self, rows: &[Value]) -> Result<(), String> {
        let mut names: Vec<String> = Vec::new();
        for row in rows {
            let fields = match row {
                Value::Object(fields) => fields,
                Value::Array(_) => {
                    return Err("a new table needs names for its columns: use -C".into());
                }
                other => return Err(not_a_row(other)),
            };
            for (name, value) in fields.iter() {
                if !matches!(value, Value::Undefined) && !names.iter().any(|known| **known == *name)
                {
                    names.push(name.to_string());
                }
            }
        }
        if names.is_empty() {
            return Err("the rows have no fields to make a table of".into());
        }
        self.create(&names).map_err(|error| error.to_string())
    }

    fn complete(&mut self) -> Result<(), String> {
        let waiting = self.waiting.take().unwrap_or_default();
        if !waiting.is_empty() {
            self.create_for(&waiting)?;
            for (at, row) in waiting.iter().enumerate() {
                self.insert(row).map_err(|error| format!("row {}: {error}", at + 1))?;
            }
        }
        self.connection().execute_batch("COMMIT").map_err(|error| error.to_string())?;
        self.is_complete = true;
        Ok(())
    }

    fn explain(&self, error: impl ToString) -> io::Error {
        io::Error::other(format!("{}: {}", self.file, error.to_string()))
    }
}

impl Results for Table {
    fn write(&mut self, value: Value) -> io::Result<()> {
        for row in rows(value) {
            self.count += 1;
            match &mut self.waiting {
                Some(waiting) => waiting.push(row),
                None => self
                    .insert(&row)
                    .map_err(|error| self.explain(format!("row {}: {error}", self.count)))?,
            }
        }
        Ok(())
    }

    fn finish(&mut self) -> io::Result<()> {
        self.complete().map_err(|error| self.explain(error))
    }
}

impl Drop for Table {
    /// Leaves everything as it was, if something went wrong. SQLite does that for what is
    /// in the file.
    fn drop(&mut self) {
        drop(self.connection.take());
        if self.file_is_new && !self.is_complete {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

/// The rows in a result: a list of lists or objects has many, and `undefined` has none.
fn rows(value: Value) -> Vec<Value> {
    match &value {
        Value::Undefined => Vec::new(),
        Value::Array(items) => {
            let is_row = |item: &Value| {
                matches!(item, Value::Array(_) | Value::Object(_) | Value::Undefined)
            };
            if items.iter().all(|item| is_row(&item)) {
                items.iter().filter(|item| !matches!(item, Value::Undefined)).collect()
            } else {
                vec![value]
            }
        }
        _ => vec![value],
    }
}

fn not_a_row(value: &Value) -> String {
    format!("a row must be an object or a list, not {}", value.kind())
}

fn list(parts: impl Iterator<Item = String>) -> String {
    parts.collect::<Vec<_>>().join(", ")
}

/// A value as SQLite can keep it. Lists and objects are written as JSON.
fn stored(value: &Value) -> Cell {
    match value {
        Value::Undefined | Value::Null => Cell::Null,
        Value::Boolean(value) => Cell::Integer((*value).into()),
        Value::Bytes(bytes) => Cell::Blob(bytes.to_vec()),
        Value::Number(number) => {
            if let Some(whole) = number.to_i64() {
                return Cell::Integer(whole);
            }
            // SQLite keeps about 16 digits. Text keeps the rest.
            let near = number.to_f64();
            match dtl::values::Number::from_f64(near) {
                Some(same) if same == *number => Cell::Real(near),
                _ => Cell::Text(number.to_string()),
            }
        }
        other => Cell::Text(cell(other)),
    }
}
