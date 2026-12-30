//! Reading and writing SQLite databases.

mod support;

use rusqlite::Connection;
use std::path::PathBuf;
use support::dtl;

/// A folder that is gone after the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("dtl-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    fn file(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_string()
    }

    fn database(&self, name: &str, content: &str) -> String {
        let file = self.file(name);
        Connection::open(&file).unwrap().execute_batch(content).unwrap();
        file
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[track_caller]
fn prints(args: &[&str], input: &str, expected: &str) {
    let result = dtl(args, input);
    assert_eq!((result.output.as_str(), result.code), (expected, 0), "{args:?} {}", result.errors);
}

#[track_caller]
fn fails(args: &[&str], input: &str, code: i32, message: &str) {
    let result = dtl(args, input);
    assert_eq!((result.output.as_str(), result.code), ("", code), "{args:?}");
    assert!(result.errors.contains(message), "{args:?}: {}", result.errors);
}

const SHOP: &str = "
    CREATE TABLE orders (id INTEGER PRIMARY KEY, who TEXT, price REAL, note DEFAULT 'none');
    INSERT INTO orders VALUES (1, 'Ada', 2.5, NULL), (2, 'Grace', 120, x'00ff');
    CREATE TABLE \"odd \"\"name\" (a);";

#[test]
fn reads_tables_and_queries() {
    let folder = Folder::new("read");
    let file = &folder.database("shop.db", SHOP);
    let rows = "{\"id\":1,\"who\":\"Ada\",\"price\":2.5,\"note\":null}\n\
                {\"id\":2,\"who\":\"Grace\",\"price\":120,\"note\":\"AP8=\"}\n";
    prints(&["-t", "orders", "-O", "json-lines", file], "", rows);
    prints(&["-t", "orders", "-m", "all", "-e", "length($.)", file], "", "2\n");
    prints(&["-t", "odd \"name", file], "", "[]\n");
    prints(&["-q", "SELECT count(*) AS n FROM orders", file], "", "{\"n\":2}\n");
    fails(&[file], "", 2, "more than one table: use -t with one of odd \"name, orders");
    fails(&["-t", "nope", file], "", 2, "no such table: nope");
    fails(&["-q", "DELETE FROM orders", file], "", 2, "readonly");
    fails(&["-q", "SELECT 1 AS a, 2 AS a", file], "", 2, "two columns have the name a");
}

#[test]
fn makes_a_table_and_keeps_every_value() {
    let folder = Folder::new("make");
    let file = &folder.file("new.db");
    let input = r#"[{"n":9223372036854775807,"r":0.1,"big":12345678901234567890.5,"t":true},
                    {"n":null,"list":[1,{"a":2}],"text":"1"}]"#;
    prints(&["-I", "json", "-o", file, "-T", "t"], input, "");
    let kept = "{\"n\":9223372036854775807,\"r\":0.1,\"big\":\"12345678901234567890.5\",\"t\":1,\
                \"list\":null,\"text\":null}\n\
                {\"n\":null,\"r\":null,\"big\":null,\"t\":null,\
                \"list\":\"[1,{\\\"a\\\":2}]\",\"text\":\"1\"}\n";
    prints(&["-O", "json-lines", file], "", kept);
}

#[test]
fn adds_rows_to_a_table() {
    let folder = Folder::new("add");
    let file = &folder.database("shop.db", SHOP);
    let to_orders =
        |args: &[&str], input: &str| dtl(&[&["-o", file, "-T", "orders"], args].concat(), input);
    // Fields that are missing get the default, and undefined is no row.
    let new = "{\"who\":\"Alan\"}\n{\"skip\":1}\n";
    let result = to_orders(&["-I", "json-lines", "-e", "?($skip $nothing $.)"], new);
    assert_eq!(result.code, 0, "{}", result.errors);
    let last = "SELECT * FROM orders WHERE id > 2";
    let alan = "{\"id\":3,\"who\":\"Alan\",\"price\":null,\"note\":\"none\"}\n";
    prints(&["-q", last, file], "", alan);
    // From the database to itself.
    let copy = ["-t", "orders", "-C", "who,price", file.as_str()];
    let result = to_orders(&copy, "");
    assert_eq!(result.code, 0, "{}", result.errors);
    prints(
        &["-q", "SELECT count(*) AS n, count(price) AS p FROM orders", file],
        "",
        "{\"n\":6,\"p\":4}\n",
    );
}

#[test]
fn a_mistake_adds_nothing() {
    let folder = Folder::new("mistake");
    let file = &folder.database("shop.db", SHOP);
    let before = std::fs::read(file).unwrap();
    let rows = "{\"who\":\"Alan\"}\n{\"nope\":1}\n";
    for threads in ["1", "3"] {
        let args = ["-j", threads, "-I", "json-lines", "-o", file, "-T", "orders"];
        fails(&args, rows, 2, "row 2: table orders has no column named nope");
        fails(&args, "{\"who\":\"Alan\"}\n{bad\n", 2, "line 2: ");
        assert_eq!(std::fs::read(file).unwrap(), before);
    }
    // A database that would be new is not left behind.
    let new = &folder.file("new.db");
    fails(&["-I", "json-lines", "-o", new, "-T", "t"], "{\"a\":1}\n{bad\n", 2, "line 2: ");
    fails(&["-I", "json", "-o", new, "-T", "t"], "5", 2, "a row must be an object or a list");
    fails(&["-I", "json", "-o", new, "-T", "t"], "[[1]]", 2, "use -C");
    assert!(!std::path::Path::new(new).exists());
    // Something that is not a database is not touched.
    let text = &folder.file("text.csv");
    std::fs::write(text, "a,b\n").unwrap();
    fails(&["-I", "json", "-O", "sqlite", "-o", text, "-T", "t"], "{\"a\":1}", 2, "not a database");
    assert_eq!(std::fs::read_to_string(text).unwrap(), "a,b\n");
}

#[test]
fn options_that_do_not_fit_are_reported() {
    fails(&["-t", "x", "a.json"], "", 1, "the input is not SQLite");
    fails(&["-T", "x", "a.json"], "", 1, "the output is not SQLite");
    fails(&["-I", "sqlite"], "", 1, "only be read from a file");
    fails(&["-O", "sqlite", "-T", "x", "a.json"], "", 1, "name it with -o");
    fails(&["-o", "x.db", "a.json"], "", 1, "name the table");
    fails(&["-t", "x", "-q", "y", "x.db"], "", 1, "not both");
    fails(&["missing.db"], "", 2, "cannot read missing.db");
}
