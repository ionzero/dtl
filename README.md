# DTL

The native implementation of DTL, the Data Transformation Language. It follows
[the specification](docs/specification.md), and the transforms in
[`conformance/`](conformance/README.md) check that.

## What works now

| Crate | Job |
| --- | --- |
| `dtl-syntax` | Turns expression text into a syntax tree, and checks stored transforms |
| `dtl` (published as `dtl-rs`) | Runs transforms: operators, paths, helper calls and `apply()` |
| `dtl-values` | DTL's types, numbers, truth, coercion, equality, order and JSON |
| `dtl-c` | The C interface, for other languages |
| `dtl-cli` | The `dtl` and `dtlr` commands |

All 6.0 helpers exist, and `tz_offset()`. Input can be copied in, or stay with the
host and be read when it is needed. Other
languages have packages of their own, which contain this one; see [Names](#names).

```sh
cargo install --path crates/dtl-cli                       # install dtl and dtlr
dtl -e '$price * 2' data.json
dtlr data.json                                            # explore the data
cargo run --bin dtl-parse -- '$price * 2'                 # print a syntax tree
cargo test
./test-languages.sh                                       # the packages next to this one
```

## Names

The package for a language is called `dtl` if that is free where the language keeps
its packages. Where names belong to an owner it is `ionzero/dtl`, and otherwise it is
`dtl-xx`. This repository is `ionzero/dtl`.

| Language | Package | In a program | Repository |
| --- | --- | --- | --- |
| C and C++ | `libdtl` | `#include <dtl.h>`, `-ldtl` | This one |
| Go | `ionzero.com/dtl/v7` | `import "ionzero.com/dtl/v7"` | `ionzero/dtl-go` |
| JavaScript | `dtl-js` | `import DTL from 'dtl-js'` | `ionzero/dtl-js` |
| Python | `dtl-py` | `import dtl` | `ionzero/dtl-py` |
| Rust | `dtl-rs` | `use dtl` | This one |

`dtl` itself is another project's on npm, PyPI and crates.io.

A Rust program that uses `dtl-rs` should be built with `PCRE2_SYS_STATIC=1`, as
`.cargo/config.toml` does here. Otherwise it uses the PCRE2 of the system, if there is
one, and a regex could mean something else on another machine.

## Releases

All packages have the version of the DTL inside them, and are released together. The
workflows in `.github/workflows` do most of it:

1. Change the version in `crates/*/Cargo.toml` and `crates/dtl-c/include/dtl.h`, and tag
   the commit, such as `v7.0.0`. After a while there is a draft on the Releases page, with
   `libdtl` and the commands for each platform.
2. Look at the draft and publish it. This also puts the Rust packages on crates.io, where
   a version stays for good.
3. In `dtl-go`, start *Update DTL* on the Actions page, merge its pull request, and tag it.
4. In `dtl-py`, change the versions in `Cargo.toml`, and tag it.
5. In `dtl-js`, do the same as its README says.

If only one package needs a fix, the last number of its version goes up by itself,
and the first two numbers stay those of DTL.

Every change is tested with the packages for Go, Python and JavaScript too. To do that
here, put `dtl-go`, `dtl-py` and `dtl-js` next to this repository, and run `./test-languages.sh`.

[Plans](docs/plans.md) has what is decided for later versions.

## The dtl command

It takes the same options as the `dtl` of dtl-js (`dtl --help` lists them), and
gives the same output, except for these:

| Case | dtl-js 6.0 | Here |
| --- | --- | --- |
| Large and precise numbers | Rounded to about 16 digits | Exact; division keeps 20 decimal places |
| Object keys that are whole numbers | Moved to the front | Stay where they were |
| `true` and `false` in CSV | `1` and nothing | `true` and `false` |
| `-C` with a list of objects | One row of JSON | A row for each object |
| `-O` when reading standard input without `-I` | Ignored | Followed |
| `-p file.json` | Takes the file name as the size | 4 spaces, and reads the file |
| CSV with a blank line | Stops, and prints nothing | The line is skipped |
| CSV with a byte order mark | It becomes part of the first name | Removed |
| A list or object inside a line of plain text | `2,3` or `[object Object]` | JSON |
| Unknown options, and errors in the input | Often ignored, with exit code 0 | An error |
| YAML on a terminal | A colored summary | YAML |
| `--init` | Loads JavaScript | Not available |

The limits on size are off for this command, because large files are what it is
for. The limit of 100 ms on one regex match still applies.

`dtl --validate FILE` checks a transform without running it. It exits with 0 if the
transform is valid and 1 if it is not.

## The dtlr command

`dtlr data.json` loads data to explore, runs the expressions you type on it, and
explains DTL.

- **Explore:** Tab completes the fields of your data, also for `$item` inside
  `map()` and similar helpers. `.shape` shows the fields, their types and an example
  of each. `.use` makes a result the new input. It reads every file type `dtl` does.
- **Try:** a mistake is pointed at. An open bracket or quote continues on the next
  line. Ctrl-C stops an expression without losing the session. `.import` loads named
  transforms, which every later expression can use.
- **Learn:** `.help map` explains a helper, `.help paths` a topic, and `.help json`
  finds everything that mentions a word. The syntax of a helper appears as you type
  its name. The examples in the help are run when they are shown.

`.help` lists the commands. Those of the JavaScript `dtlr` all work. New are
`.shape`, `.try` and `.view`.

## Settings

A transform cannot change these. Set them on the engine (`engine.settings`), or
for one run (`Options`).

| Setting | Default | What it does |
| --- | --- | --- |
| `regex_time_limit` | 100 ms | Stops one regex match that runs away |
| `time_limit` | None | Stops a run that takes too long in all |
| `max_value_size` | 50 MB | The largest text or bytes value |
| `max_total_size` | 250 MB | The largest result, and the largest list or object on the way |
| `host_cache_size` | 16 MB | How much to remember of input that stays with the host |
| `depth` | 50 | How deeply transforms may call each other |
| `tetchy` | Off | Stops when a value cannot be used |

**Set `time_limit` if transforms come from people you do not trust.** Many quick
steps can add up to a very long run, and the regex limit is only for one match.

Sizes count the bytes of text, and 16 for each value. If the input is larger than
a limit, values and lists on the way may be as large as the input; the result may
not. The limits stop growth that runs away, and are not an exact limit on memory:
in tests, runaway transforms were stopped at between 14 MB and 1.1 GB.

## Input that stays with the host

`apply()` takes a copy of the input. `apply_host()` (`dtl_apply_host()` in C) asks
the host for each part when it is needed, and gives the same result. The host
answers two questions about a path: what is there, and what the keys of an object
are. It can answer with a value, with "a list of this length" or "an object", or
with a whole record at once.

A million rows of four fields, held by a C program:

| Transform | Copied in | Read as needed |
| --- | --- | --- |
| One field of the last row | 1.5 s, 933 MB | 0.002 s, 2 MB |
| Test one field of every row | 3.9 s, 933 MB | 2.8 s, 50 MB |
| Use every field of every row | 4.5 s, 1,055 MB | 8.8 s, 179 MB |

So copy small input, and input that is mostly used if there is memory for it.

## The C interface

It is a library called `libdtl`, and `crates/dtl-c/include/dtl.h` describes it.
`crates/dtl-c/install.sh` installs it for `pkg-config` and CMake, and `package.sh` makes
an archive for others to download. `crates/dtl-c/README.md` is for its users. `dtl_options_stop()` stops a run from another
thread, and `dtl_options_set_data()` gives something to the helpers of one run. `crates/dtl-c/tests/interface.c` shows every
part in use.

## Building

Regexes use PCRE2, which is C, so building needs a C compiler.
`.cargo/config.toml` sets `PCRE2_SYS_STATIC=1`, which builds the PCRE2 that comes
with the `pcre2-sys` crate and ignores any on the system. A project that uses
these crates should set it too, so that a regex means the same everywhere.

Time zones come from the files of the operating system. On Windows, which has
none, they are built in.

## Source files in dtl

| File | Job |
| --- | --- |
| `engine.rs` | `Engine`: the way in |
| `options.rs` | The settings, and what a host can provide for a run |
| `size.rs` | The limits on size |
| `transform.rs` | Finds the transform to run and fills in its output |
| `expression.rs` | Evaluates syntax trees: operators, paths, ranges and objects |
| `helper/mod.rs` | A helper: its names, and a function for each type of first argument |
| `helper/registry.rs` | Finds a helper and chooses which of its functions to run |
| `helper/docs.json` | Syntax, result and description of every built-in helper |
| `helper/args.rs` | Reading arguments, shared by the helpers |
| `helper/language.rs` | The helpers the language itself depends on |
| `helper/iterate.rs` | `map`, `grep`, `reduce`, `sort` and others that run a transform on each item |
| `helper/lists.rs`, `objects.rs`, `tree.rs` | Lists, objects, `flatten` and `inject` |
| `helper/text.rs`, `pattern.rs`, `sprintf.rs` | Text, regex and formatting |
| `helper/dates.rs`, `calendar.rs` | `now`, `strftime`, `tz_offset`, and the calendar beneath them |
| `helper/math.rs`, `random.rs`, `crypto.rs` | Numbers, chance, hashes and keys |
| `helper/data.rs`, `json.rs` | Encodings, bits and JSON |
| `regex/mod.rs` | Compiles patterns, finds matches and limits their time |
| `regex/pcre.rs` | A safe layer over PCRE2, with all of the unsafe code |
| `run.rs` | What an expression or helper can see and do |
| `cache.rs` | Remembers parsed expressions and regexes |
| `error.rs` | Everything that can stop a transform |

`tests/compatibility.rs` replays 951 transforms recorded from the DTL 6.0 test
suite. Results must match, or be listed in `tests/corpus/changed.json` with a
reason. `tests/formatting.rs` compares helpers with answers from Python and
Node.js. `tests/always_runs.rs` gives every helper awkward values and checks
that none stops the transform. `tests/limits.rs` runs patterns that would never
finish, and `tests/sizes.rs` transforms that would never stop growing.
`tests/host_control.rs` runs the recorded transforms again with the input left at
the host, and makes the reads fail one by one. `tests/zones.rs` compares time zones with Python. `tests/regex.rs` lists
where PCRE2 differs from JavaScript. `tests/builtins.rs` covers the places where a
helper deliberately differs from 6.0.

## Source files in dtl-c

| File | Job |
| --- | --- |
| `include/dtl.h` | The interface, with its documentation |
| `value.rs` | Making and reading values |
| `engine.rs`, `options.rs` | Running transforms, and the settings |
| `helper.rs` | Helpers written in the host's language |
| `host.rs` | Input that stays with the host |
| `error.rs` | Error codes and messages |
| `install.sh`, `cmake/` | Installing it for `pkg-config` and CMake |
| `hide.sh` | Hides PCRE2 and the Rust library inside the static library |
| `notices.py` | Collects the licenses of what is inside |
| `package.sh`, `tests/installed.sh` | Making and testing an archive |

## Source files in dtl-cli

| File | Job |
| --- | --- |
| `bin/dtl.rs`, `bin/dtlr.rs` | The two programs |
| `failure.rs`, `transform.rs` | Errors, and reading transforms |
| `args.rs`, `help.txt` | The command line |
| `plan.rs` | Works out the formats and modes from the options and file names |
| `stream.rs` | Standard input and output, and output files |
| `input/` | Readers: lines and JSON in `mod.rs`, then `csv.rs`, `yaml.rs` and `json5.rs` |
| `output/` | Writers: `json.rs`, `csv.rs`, `unix.rs` and `yaml/` |
| `repl/session.rs`, `commands.rs` | What `dtlr` remembers, and its commands |
| `repl/complete.rs`, `place.rs`, `editor.rs` | Tab completion, hints and line editing |
| `repl/help.rs`, `similar.rs`, `topics.rs`, `topics/` | The help. The text about each helper is in `dtl`, in `helper/docs.json` |
| `repl/shape.rs`, `suggest.rs`, `show.rs` | Describing data, suggesting expressions, and printing |
| `repl/load.rs`, `external.rs` | Files, editors and pagers |

`tests/explorer.rs` tests `dtlr`. `tests/js_tool.rs` replays 71 command lines and 777 random files recorded from
the JavaScript tool and its libraries. `tests/command.rs` covers the differences.

## Source files in dtl-syntax

| File | Job |
| --- | --- |
| `ast.rs` | The syntax tree |
| `grammar.rs` | The PEG grammar, and how it builds the tree and limits nesting |
| `validate.rs` | Checks every expression in a transform |
| `builtins.rs` | Names of the built-in helpers |
| `error.rs` | Parse errors and their location |
| `main.rs` | The `dtl-parse` command |

## Source files in dtl-values

| File | Job |
| --- | --- |
| `value.rs` | The `Value` type, and which values are true |
| `collections/` | Arrays and objects, whose contents can be here or with the host |
| `host/mod.rs` | What a host must do to keep the input: the `Host` trait |
| `host/source.rs`, `cache.rs` | Reading from the host during a run, and remembering it |
| `number/` | Exact decimal numbers: `text.rs`, `divide.rs` and `power.rs` |
| `coerce.rs` | Every rule for turning one type into another, and tetchy mode |
| `compare.rs` | `==`, `<=>` and the default order for `sort()` |
| `bytes.rs` | Text encodings for `to_bytes()` and `from_bytes()` |
| `json.rs` | Reading and writing JSON |

`tests/corpus/arithmetic.jsonl` holds 3,700 calculations with answers worked out
separately in Python.

## Compatibility with DTL 6.0

`tests/compatibility.rs` compares each tree with the one DTL 6.0 produced:

- `dtl6-suite.jsonl`: the 1,026 expressions parsed by the 6.0 test suite.
- `dtl6-mutated.jsonl`: 20,000 distinct random edits of those.

A difference must be a change of precedence or match a rule in
`tests/support/differences.rs`. Anything else fails the test.
