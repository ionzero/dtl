//! Writing CSV.

use super::{cell, flatten, Style};
use dtl::values::{default_order, Coercer};
use dtl::Value;
use std::collections::HashMap;
use std::io::{self, Write};

pub struct Csv {
    pub delimiter: String,
    /// The columns to write. Without these, every field found is a column.
    pub columns: Option<Vec<String>>,
    pub header_is_due: bool,
}

impl Style for Csv {
    fn write(&mut self, value: &Value, out: &mut dyn Write) -> io::Result<()> {
        let rows = rows(value);
        let Some(columns) = self.columns.clone() else { return self.write_all_fields(&rows, out) };
        self.header(&columns, out)?;
        for row in rows {
            let cells = match &row {
                Value::Array(items) => {
                    items.iter().take(columns.len()).map(|item| cell(&item)).collect()
                }
                row => columns.iter().map(|column| cell(&find(row, column))).collect::<Vec<_>>(),
            };
            self.line(&cells, out)?;
        }
        Ok(())
    }
}

/// A list of lists or objects is many rows. Anything else is one.
fn rows(value: &Value) -> Vec<Value> {
    let is_row = |item: Value| matches!(item, Value::Array(_) | Value::Object(_));
    match value {
        Value::Array(items) if items.iter().all(is_row) => items.iter().collect(),
        row => vec![row.clone()],
    }
}

/// A field by its name, or by a path such as `address.city`.
pub fn find(row: &Value, column: &str) -> Value {
    let field = |value: &Value, key: &str| match value {
        Value::Object(fields) => fields.get(key),
        Value::Array(items) => key.parse().ok().and_then(|at| items.get(at)),
        _ => None,
    };
    field(row, column).unwrap_or_else(|| {
        let keys = column.split(['.', '[', ']']).filter(|key| !key.is_empty());
        keys.fold(row.clone(), |value, key| field(&value, key).unwrap_or_default())
    })
}

impl Csv {
    /// Writes objects with a column for every value anywhere inside them.
    fn write_all_fields(&mut self, rows: &[Value], out: &mut dyn Write) -> io::Result<()> {
        let mut columns: Vec<Value> = Vec::new();
        let mut known: HashMap<String, ()> = HashMap::new();
        let mut flat_rows = Vec::with_capacity(rows.len());
        for row in rows {
            let mut flat = Vec::new();
            flatten(row, "", &mut flat);
            for (at, (key, _)) in flat.iter().enumerate() {
                // The columns of a list are its positions.
                let is_list = matches!(row, Value::Array(_));
                let column = if is_list { Value::from(at as i64) } else { Value::text(&**key) };
                if known.insert(name(&column), ()).is_none() {
                    columns.push(column);
                }
            }
            flat_rows.push(flat);
        }
        columns.sort_by(default_order);
        let columns: Vec<String> = columns.iter().map(name).collect();
        if !columns.is_empty() {
            self.header(&columns, out)?;
        }
        for (row, flat) in rows.iter().zip(flat_rows) {
            let cells: Vec<String> = match row {
                Value::Array(items) => items.iter().map(|item| cell(&item)).collect(),
                Value::Object(_) => {
                    let flat: HashMap<_, _> =
                        flat.iter().map(|(key, value)| (key, value)).collect();
                    columns
                        .iter()
                        .map(|key| flat.get(key).map_or(String::new(), |v| cell(v)))
                        .collect()
                }
                single => vec![cell(single)],
            };
            self.line(&cells, out)?;
        }
        Ok(())
    }

    fn header(&mut self, columns: &[String], out: &mut dyn Write) -> io::Result<()> {
        if std::mem::take(&mut self.header_is_due) {
            self.line(columns, out)?;
        }
        Ok(())
    }

    fn line(&self, cells: &[String], out: &mut dyn Write) -> io::Result<()> {
        let quoted: Vec<String> = cells.iter().map(|cell| self.quote(cell)).collect();
        writeln!(out, "{}", quoted.join(&self.delimiter))
    }

    fn quote(&self, cell: &str) -> String {
        let has_delimiter = !self.delimiter.is_empty() && cell.contains(&self.delimiter);
        if has_delimiter || cell.contains(['"', '\n', '\r']) {
            format!("\"{}\"", cell.replace('"', "\"\""))
        } else {
            cell.to_string()
        }
    }
}

fn name(column: &Value) -> String {
    let text = Coercer::default().text(column).ok().and_then(|text| text.usable());
    text.map_or(String::new(), |text| text.to_string())
}
