# DTL

[Website](https://getdtl.org) | [Helpers](docs/helpers.md) |
[Specification](docs/specification.md) | [Bug reports](https://github.com/ionzero/dtl/issues) |
[Live help (Discord)](https://discord.gg/ECA4H3PuAE)

DTL, short for Data Transformation Language, is a language for one job: to turn data
into other data. You describe the output that you want, and DTL makes it from the input.
It is ideal for structured data from databases, APIs and files, whether you need simple
**JSON templating**, **format conversion**, or **intricate data restructuring**.

This repository is the home of the language. It has the DTL core, the `dtl` and `dtlr`
commands, a C library, and the specification. All the packages for other languages use
this same core. **A transform gives the same result everywhere.**

## What DTL looks like

DTL looks like JSON and has a very familiar syntax:

```json
{
    "out": {
        "name": "(: $first_name & ' ' & $last_name :)",
        "order_total": "(: $order_subtotal + $tax_amt :)",
        "origin": "Import from legacy database",
        "large_items": "(: grep($items '(: $item.price > 100 :)') :)",
        "address": "(: $. -> address :)"
    },
    "address": {
        "street": "(: $address1 :)",
        "city": "(: $addr_city :)"
    }
}
```

- `name` puts two fields together, with a space between them.
- `order_total` is the sum of two fields.
- `origin` is not in happy tags, `(:` and `:)`. Thus DTL copies it as it is.
- `large_items` has only the items with a price of more than 100.
- `address` sends the data to a second transform.

## Get DTL

| To use DTL in | Get | Start here |
| --- | --- | --- |
| A terminal | The `dtl` and `dtlr` commands | [The next section](#the-commands) |
| JavaScript | `npm install dtl-js` | [dtl-js](https://github.com/ionzero/dtl-js) |
| Python | `pip install dtl-py` | [dtl-py](https://github.com/ionzero/dtl-py) |
| Go | `go get ionzero.com/dtl/v7` | [dtl-go](https://github.com/ionzero/dtl-go) |
| C and C++ | The `libdtl` archive | [libdtl](crates/dtl-c/README.md) |
| Rust | `cargo add dtl-rs` | [Use DTL in Rust](docs/running-transforms.md#use-dtl-in-rust) |
| Your editor | Colors and snippets | [dtl-editors](https://github.com/ionzero/dtl-editors) |

## The commands

`dtl` converts and transforms data. `dtlr` is an interactive tool that lets you look at data and try
expressions.

### Install the commands

1. Download the `dtl-tools` archive for your computer from the
   [Releases page](https://github.com/ionzero/dtl/releases).
2. Extract the archive.
3. Move `dtl` and `dtlr` to a folder that is in your `PATH`.
4. Move `man/man1/dtl.1` and `man/man1/dtlr.1` to a folder for manual pages, for example
   `/usr/local/share/man/man1`.
5. Type `dtl --version` to make sure that the installation is correct.

You can also put the full folder in your `PATH`, and not move the files.

You can also build the commands from the source. You must have Rust and a C compiler:

```sh
PCRE2_SYS_STATIC=1 cargo install dtl-cli
```

This does not install the manual pages. They are in
[crates/dtl-cli/man](crates/dtl-cli/man).

### Transform files with dtl

`dtl` reads and writes JSON, JSON lines, YAML, CSV, SQLite and plain text. Use it to convert
formats, to transform large quantities of data, and for ETL.

```sh
# Convert movies.json to YAML
dtl -o movies.yaml movies.json

# How many movies are there?
dtl -e 'length($.)' movies.json

# Get all the movies that have Bill Murray in the cast
dtl -e 'grep($. "(: member($item.cast `Bill Murray`) :)")' movies.json

# Use the transform in transform.dtl on a CSV file
dtl -f transform.dtl input.csv

# Write three fields of each record as CSV
dtl -O csv -C first_name,last_name,primary_email input.json

# Transform a CSV file, and add the results to a table in SQLite
dtl -f transform.dtl -o sales.db -T orders orders.csv

# Get data out of SQLite with a query
dtl -q 'SELECT * FROM orders WHERE total > 100' -O csv sales.db

# Use all the processors but one for a large file
dtl -j auto -f transform.dtl -o clean.jsonl big.jsonl

# Find the mistakes in a transform
dtl --validate transform.dtl
```

`dtl --help` shows all the options, and `man dtl` explains them with examples.
[The dtl and dtlr commands](docs/commands.md) has more details, and the differences from
DTL 6.

### Look at data with dtlr

```
$ dtlr movies.json
Input data: array of 3 items

Some expressions to try with this data:

  length($.)
  map($. "(: $item.title :)")
  grep($. "(: $item.year >= 1984 :)")
```

Type an expression, and `dtlr` shows its result. The Tab key completes field names and
helper names. Without a file, `dtlr` starts with an example order that you can try
expressions on. `.help` starts the built-in help, which is also a good way to learn DTL.

## Learn DTL in ten minutes

### 1. Happy tags

A DTL expression is always between happy tags: `(:` and `:)`. They are called that because
they look like happy faces. DTL copies all other text without a change.

The tags must be the first and the last characters of the text. `"Total: (: $total :)"` is
ordinary text. Write `"(: 'Total: ' & $total :)"`.

### 2. Get data

`$name` is a field of the input, and `$.` is all of the input. Use dots to go into the
data: `$user.address.street`. For lists, use a number: `$items.0`, or `$items[-1]` for the
last item.

And here's a bit of good news: data that is not there does not stop DTL. The result is
`undefined`. No drama, no crash.

### 3. No commas

In DTL, a comma is the same as a space. `math.max($a $b)` and `math.max($a, $b)` are the same.

### 4. Operators

| To | Use | Example | Result |
| --- | --- | --- | --- |
| Calculate | `+ - * / % ^` | `(2 + 3) * 4` | `20` |
| Put text, lists or objects together | `&` | `'item ' & 3` | `item 3` |
| Compare | `== != < > <= >=` | `$age >= 18` | `true` or `false` |
| Combine conditions | <code>&& &#124;&#124; !</code> | `$paid && !$sent` | One of the two values |
| Make a list of numbers | `..` | `1..4` | `[1 2 3 4]` |
| Find a pattern | `=~` | `$name =~ /^A/` | `true` or `false` |

**Put a space on each side of an operator.** A field name can have almost all
characters in it. Thus `$price*2` is the field with the name `price*2`, and the usual result is
`undefined`. `$price * 2` is a calculation.

**`+` always adds numbers, and `&` always puts values together.** `'a' + 'b'` is
`undefined`, and `'a' & 'b'` is `ab`.

### 5. The first value controls the type

DTL changes the other values to the type of the first value. `"5" + 5` is `10`, because
`+` always uses numbers.

This is important when you compare text from a form or a CSV file. `"9" >= 18` compares
text, and the result is `true`. Use `num()` to compare numbers: `num($age) >= 18`.

### 6. Helpers

DTL has more than 100 helpers: `uc($name)`, `math.round($number)`, `split($text ',')`.
[The list of helpers](docs/helpers.md) shows all of them.

### 7. Conditions

`?($condition $value_if_true $value_if_false)` selects one of two values:

```
(: ?(empty($address) 'no address' $address.city) :)
```

`empty()` tells you if a value has no content: `undefined`, `null`, or an empty text, list
or object. `0` is not empty. `fne()` gives the first value that is not empty:
`fne($nickname $first_name 'friend')`.

### 8. Lists

Some helpers use an expression for each item of a list. Put that expression in quotation
marks, with its own tags. In it, `$item` is the item, `@index` is its position, and `@all`
is the full list.

| Expression | Result |
| --- | --- |
| `map($people '(: $item.name :)')` | The name of each person |
| `grep($people '(: $item.age >= 18 :)')` | Only the adults |
| `sort_by($people '(: $name :)')` | The people in the sequence of their names |
| `reduce($orders '(: $memo + $item.total :)' 0)` | The sum of all totals |

### 9. More than one transform

A file can have many transforms. DTL starts with the transform that has the name `out`.
`->` sends data to a different transform: `$customer -> person`. In helpers, use the name:
`map($customers 'person')`.

A transform can see only the data that you send to it. That is a good thing. It makes each
transform easy to understand and to test.

### 10. DTL math is real math

In many languages, `0.1 + 0.2` is `0.30000000000000004` (seriously, try it). In DTL, it is
`0.3`. Addition, subtraction and multiplication are always exact.

## Why use DTL?

- **It is clear.** DTL does data transformation and nothing else. The transform looks like
  the output.
- **It is portable.** A transform is data. You can keep it in a file or a database, and
  use it from each language that has a DTL package.
- **It is safe.** A transform cannot read files, use the network or change its input. If
  you do not know who wrote a transform, also set a
  [time limit](docs/running-transforms.md#settings).
- **It is stable.** DTL has been in production since 2013, and does many millions of
  transformations each day.
- **It is easy to test.** The same input always gives the same output.

## Where did DTL come from?

Truth be told, DTL was not originally intended to be its own thing. It began as an
expression language inside a meta-programming engine that
[Jay Kuri](https://github.com/ionzero) built at Ionzero. One of the first applications of
that engine linked other systems together, and it needed a way to say how the data of one
system maps to another, without hard-coded custom code.

It turned out that DTL was useful for far more than that. So it became a self-contained
module, and then an open source project, in the hope that others find it as useful and as
powerful as we have.

For ten years, the JavaScript implementation *was* DTL. Version 7 is a new, native core
that all languages share. [What changed from DTL 6](docs/specification.md#changes-from-dtl-60)
has the full list of differences.

## Get help

- `dtlr` has built-in help. Type `.help`.
- Ask a question on the [DTL Discord](https://discord.gg/ECA4H3PuAE).
- Did you find a bug, or do you have an idea? Please open an
  [issue](https://github.com/ionzero/dtl/issues).
- Do you want to work on DTL? Read [Development](docs/development.md).

## License

LGPL 2.1 or later. See [LICENSE](LICENSE).
