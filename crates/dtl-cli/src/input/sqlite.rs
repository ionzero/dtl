//! Reading rows from an SQLite database. The file is opened only for reading, so a
//! query cannot change anything in it.

use dtl::values::{Number, Object};
use dtl::Value;
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags, Row};
use std::fs::File;

pub struct Rows {
    connection: Connection,
    query: String,
}

impl Rows {
    /// Reads a table, or the result of a query. If neither is named, there must be
    /// only one table.
    pub fn open(file: &str, table: Option<&str>, query: Option<&str>) -> Result<Self, String> {
        let connection = connect(file)?;
        let query = match (query, table) {
            (Some(query), _) => query.to_string(),
            (None, Some(table)) => select(table),
            (None, None) => match &tables(&connection)?[..] {
                [] => return Err("it has no tables".into()),
                [table] => select(table),
                many => {
                    let names = many.join(", ");
                    return Err(format!("it has more than one table: use -t with one of {names}"));
                }
            },
        };
        Ok(Rows { connection, query })
    }

    /// Gives each row to `handle`, as it is read, until there is an error.
    pub fn each<E>(
        &self,
        mut handle: impl FnMut(Result<Value, String>) -> Result<(), E>,
    ) -> Result<(), E> {
        let mut statement = match self.connection.prepare(&self.query) {
            Ok(statement) => statement,
            Err(error) => return handle(Err(error.to_string())),
        };
        let names: Vec<_> = statement.column_names().map(String::from).collect();
        // An object would keep only one of them.
        if let Some(name) = twice(&names) {
            let problem = format!("two columns have the name {name}: rename one with AS");
            return handle(Err(problem));
        }
        let mut rows = match statement.query([]) {
            Ok(rows) => rows,
            Err(error) => return handle(Err(error.to_string())),
        };
        loop {
            match rows.next() {
                Ok(Some(row)) => handle(object(row, &names).map_err(|error| error.to_string()))?,
                Ok(None) => return Ok(()),
                Err(error) => return handle(Err(error.to_string())),
            }
        }
    }

    /// All the rows, as one list.
    pub fn all(&self) -> Result<Value, String> {
        let mut rows = Vec::new();
        self.each(|row| row.map(|row| rows.push(row)))?;
        Ok(rows.into())
    }
}

/// Every table, by its name.
pub fn everything(file: &str) -> Result<Value, String> {
    let read = |table: String| -> Result<_, String> {
        let rows = Rows::open(file, Some(&table), None)?.all()?;
        Ok((table.as_str().into(), rows))
    };
    let tables = tables(&connect(file)?)?.into_iter().map(read);
    Ok(Value::Object(tables.collect::<Result<Object, _>>()?))
}

fn connect(file: &str) -> Result<Connection, String> {
    // This gives a better message than SQLite does, if there is no such file.
    File::open(file).map_err(|error| error.to_string())?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Connection::open_with_flags(file, flags).map_err(|error| error.to_string())
}

fn tables(connection: &Connection) -> Result<Vec<String>, String> {
    let read = || {
        // SQLite keeps the names that start with sqlite_ for itself.
        let mut statement = connection.prepare(
            "SELECT name FROM sqlite_schema
             WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY name",
        )?;
        let names = statement.query_map([], |row| row.get(0))?;
        names.collect::<rusqlite::Result<_>>()
    };
    read().map_err(|error| error.to_string())
}

fn select(table: &str) -> String {
    format!("SELECT * FROM {}", quoted(table))
}

/// A name as SQL wants it, whatever is in it.
pub fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn twice(names: &[String]) -> Option<&String> {
    names.iter().enumerate().find(|(at, name)| names[..*at].contains(name)).map(|(_, name)| name)
}

fn object(row: &Row, names: &[String]) -> rusqlite::Result<Value> {
    let mut fields = Object::default();
    for (at, name) in names.iter().enumerate() {
        let value = match row.get_ref(at)? {
            ValueRef::Null => Value::Null,
            ValueRef::Integer(number) => number.into(),
            // An infinite number becomes undefined, as it does everywhere in DTL.
            ValueRef::Real(number) => Number::from_f64(number).into(),
            ValueRef::Text(text) => Value::text(&*String::from_utf8_lossy(text)),
            ValueRef::Blob(bytes) => Value::bytes(bytes),
        };
        fields.extend([(name.as_str().into(), value)]);
    }
    Ok(Value::Object(fields))
}
