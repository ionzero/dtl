# Development

This page is for people who work on the DTL core. For the language, refer to the
[README](../README.md) and the [specification](specification.md).

## Build and test

You must have Rust and a C compiler. The C compiler builds PCRE2, which DTL uses for
regexes.

```sh
cargo test                                     # test the core and the commands
cargo run --bin dtl -- -e '$price * 2' data.json
cargo run --bin dtl-parse -- '$price * 2'      # show the syntax tree of an expression
crates/dtl-c/install.sh /tmp/dtl               # build the C library and install it
```

`.cargo/config.toml` sets `PCRE2_SYS_STATIC=1`. This setting builds the PCRE2 that is in the
`pcre2-sys` crate, and ignores the PCRE2 of the system. Thus a regex has the same result on
all computers.

DTL uses the time zone files of the operating system. Windows does not have these files, so
there they are part of the program.

### Test the packages for other languages

GitHub tests each change with the packages for Go, Python and JavaScript. To do the same on
your computer:

1. Put `dtl-go`, `dtl-py` and `dtl-js` in the same folder as this repository.
2. Install the tools that each package must have. Refer to its `docs/development.md`.
3. Run `./test-languages.sh`.

## Rules for the code

- Write code for people. Clear code is more important than short code.
- Put things together that belong together. A file of up to 600 lines is acceptable if it has
  one subject. Do not divide a subject only to make small files.
- Write a comment for all that is not clear to an experienced developer. If something is
  complex, tell why it is there and how it operates.
- Write technical documentation in Simplified Technical English (ASD-STE100).
- If you change the behavior of the language, change the specification and the tests at the
  same time.

## Names

The name of a package is `dtl` if the name is available. If the name has an owner in it, the
name is `ionzero/dtl`. If not, the name is `dtl-xx`. Other projects have the name `dtl` on
npm, PyPI and crates.io.

| Language | Package | In a program | Repository |
| --- | --- | --- | --- |
| C and C++ | `libdtl` | `#include <dtl.h>`, `-ldtl` | This one |
| Go | `ionzero.com/dtl/v7` | `import "ionzero.com/dtl/v7"` | `ionzero/dtl-go` |
| JavaScript | `dtl-js` | `import DTL from 'dtl-js'` | `ionzero/dtl-js` |
| Python | `dtl-py` | `import dtl` | `ionzero/dtl-py` |
| Rust | `dtl-rs` | `use dtl` | This one |

## Release a version

All packages have the version of the DTL that is in them. Release them together.

GitHub builds and tests the packages, but it cannot publish them. It has no password, token or
permission for npm, PyPI or crates.io. Do not add one. A person must publish each version.

### Build

1. Put `dtl-js`, `dtl-py` and `dtl-go` in the same folder as this repository.
2. Change the version: `./set-version.py 7.0.0 ../dtl-js ../dtl-py`, with the correct version.
3. If the dependencies of this repository changed, update the lock files of `dtl-js` and
   `dtl-py`. Refer to their `docs/development.md`.
4. Commit the changes in the three repositories, and push them.
5. Tag the commit in this repository, for example `v7.0.0`, and push the tag. Then do the same
   in `dtl-js` and `dtl-py`. Their builds use the tag in this repository.
6. Wait until each of the three repositories has a draft on its Releases page.

Only tags such as `v7.0.0` and `v7.0.0-rc1` start a build. You can push other tags, and they
start nothing. To build the files without a draft, start *Release* with *Run workflow* on the Actions page.

### Publish

Install [`gh`](https://cli.github.com) and `twine`. Log in to GitHub with `gh auth login`, to
npm with `npm login`, and to crates.io with `cargo login`. `twine` asks for a token of PyPI.

1. Examine the drafts.
2. Run `./publish.sh --dry-run 7.0.0`. It does all the checks, and shows the commands.
3. Run `./publish.sh 7.0.0`. It asks before it publishes each package. You cannot replace a
   version on a registry.
4. The first time, the script starts *Update DTL* in `dtl-go`, which makes a pull request with
   the libraries. Examine it and merge it. Then run `./publish.sh 7.0.0 go`.

If there is an error, correct it and give only the languages that remain, for example
`./publish.sh 7.0.0 js python`.

The script uses the usual command of each registry:

| Language | Command |
| --- | --- |
| Rust | `cargo publish --locked --workspace --exclude dtl-c` |
| JavaScript | `npm publish dtl-js-7.0.0.tgz` |
| Python | `twine upload *.whl` |
| Go | `git tag v7.0.0` and `git push origin v7.0.0`, in `dtl-go` |

For crates.io and PyPI, make a new token for each release, and give it only the permissions
that it must have. Remove it when you are done.

A version with a hyphen, for example `7.0.0-rc1`, is a release candidate. Users get it only if
they ask for it.

If only one package has a problem, release only that package. Increase the last number of its
version. The first two numbers must stay the same as those of DTL.

[Plans](plans.md) shows what we will add in subsequent versions.

## The crates

| Crate | Function |
| --- | --- |
| `dtl-syntax` | Changes the text of an expression into a syntax tree, and checks transforms |
| `dtl-values` | The types of DTL: numbers, truth, coercion, equality, order and JSON |
| `dtl` (on crates.io: `dtl-rs`) | Runs transforms: operators, paths, helpers and `apply()` |
| `dtl-c` | The C interface, for other languages |
| `dtl-cli` | The `dtl` and `dtlr` commands |

### Files in dtl

| File | Function |
| --- | --- |
| `engine.rs` | `Engine`: programs start here |
| `desk.rs`, `parallel.rs` | The threads: what each of them has, how many there can be, and how they divide a list |
| `options.rs` | The settings, and all that a host can give to a run |
| `size.rs` | The limits on size |
| `transform.rs` | Finds the correct transform, and makes its output |
| `expression.rs` | Evaluates syntax trees: operators, paths, ranges and objects |
| `helper/mod.rs` | One helper: its names, and a function for each type of first argument |
| `helper/registry.rs` | Finds a helper, and selects the function for the type of the argument |
| `helper/docs.json` | Syntax, result and description of every built-in helper |
| `helper/args.rs` | Functions that read arguments. All helpers use them |
| `helper/language.rs` | The helpers that are part of the language: `?`, `&`, `transform` and others |
| `helper/iterate.rs` | `map`, `grep`, `reduce`, `sort` and others that run a transform on each item |
| `helper/lists.rs`, `objects.rs`, `tree.rs` | Lists, objects, `flatten` and `inject` |
| `helper/text.rs`, `pattern.rs`, `sprintf.rs` | Text, regexes and formats |
| `helper/dates.rs`, `calendar.rs` | `now`, `strftime`, `tz_offset`, and the calendar that they use |
| `helper/math.rs`, `random.rs`, `crypto.rs` | Numbers, random values, hashes and keys |
| `helper/data.rs`, `json.rs` | Encodings, bits and JSON |
| `regex/mod.rs` | Compiles regexes, finds matches and limits the time |
| `regex/pcre.rs` | A safe layer over PCRE2, with all of the unsafe code |
| `run.rs` | All that an expression or a helper can see and do |
| `cache.rs` | Keeps expressions and regexes that DTL used before |
| `error.rs` | All the errors that can stop a transform |

### Files in dtl-syntax

| File | Function |
| --- | --- |
| `ast.rs` | The syntax tree |
| `grammar.rs` | The PEG grammar. It makes the syntax tree, and limits the depth |
| `validate.rs` | Checks every expression in a transform |
| `builtins.rs` | Names of the built-in helpers |
| `error.rs` | Parse errors and their location |
| `main.rs` | The `dtl-parse` command |

### Files in dtl-values

| File | Function |
| --- | --- |
| `value.rs` | The `Value` type, and which values are true |
| `collections/` | Arrays and objects. Their contents can be here or at the host |
| `host/mod.rs` | The `Host` trait: all that a host must do to keep the input |
| `host/source.rs`, `cache.rs` | Read data from the host during a run, and keep it for later |
| `number/` | Exact decimal numbers: `text.rs`, `divide.rs` and `power.rs` |
| `coerce.rs` | All the rules to change one type to another, and tetchy mode |
| `compare.rs` | `==`, `<=>` and the default order for `sort()` |
| `bytes.rs` | Text encodings for `to_bytes()` and `from_bytes()` |
| `json.rs` | Reads and writes JSON |

### Files in dtl-c

| File | Function |
| --- | --- |
| `include/dtl.h` | The interface, with its documentation |
| `value.rs` | Makes and reads values |
| `engine.rs`, `options.rs` | Run transforms, and set the options |
| `helper.rs` | Helpers of the host |
| `host.rs` | Input that stays with the host |
| `error.rs` | Error codes and messages |
| `install.sh`, `cmake/` | Install the library for `pkg-config` and CMake |
| `hide.sh` | Hides PCRE2 and the Rust library in the static library |
| `notices.py` | Collects the licenses of the software in the library |
| `package.sh`, `tests/installed.sh` | Make and test an archive |

### Files in dtl-cli

| File | Function |
| --- | --- |
| `bin/dtl.rs`, `bin/dtlr.rs` | The two programs |
| `failure.rs`, `transform.rs` | The errors, and how to read a transform file |
| `args.rs`, `help.txt` | The command line |
| `man/` | The manual pages. `tests/manual.rs` runs their examples, and makes sure that all the options are there |
| `plan.rs` | Finds the correct formats from the options and the file names |
| `job.rs` | Transforms one record |
| `run.rs`, `threads.rs` | Run a job on one thread or on many, and keep the sequence |
| `stream.rs` | Standard input and output, and output files |
| `input/` | Readers: lines and JSON in `mod.rs`, then `csv.rs`, `yaml.rs`, `json5.rs` and `sqlite.rs`. `source.rs` opens the input |
| `output/` | Writers: `json.rs`, `csv.rs`, `unix.rs`, `yaml/` and `sqlite.rs` |
| `repl/session.rs`, `commands.rs` | The data that `dtlr` keeps, and its commands. `example.json` is the first input |
| `repl/complete.rs`, `place.rs`, `editor.rs` | The Tab key, hints and the input line |
| `repl/help.rs`, `similar.rs`, `topics.rs`, `topics/` | The help. The text about each helper is in `dtl`, in `helper/docs.json` |
| `repl/shape.rs`, `suggest.rs`, `show.rs` | Show data, results and expressions to try |
| `repl/load.rs`, `external.rs` | Files, editors and pagers |

## The tests

| Test | Function |
| --- | --- |
| `dtl/tests/compatibility.rs` | Runs 951 transforms from the DTL 6 tests. A result must be the same, or `changed.json` must give the reason |
| `dtl/tests/host_control.rs` | Runs the same transforms with the data at the host. It also makes each read fail |
| `dtl/tests/always_runs.rs` | Gives incorrect values to each helper. No value can stop a transform |
| `dtl/tests/builtins.rs` | The helpers that are different from DTL 6 |
| `dtl/tests/formatting.rs` | Compares helpers with results from Python and Node.js |
| `dtl/tests/zones.rs` | Compares time zones with Python |
| `dtl/tests/regex.rs` | The differences between PCRE2 and JavaScript |
| `dtl/tests/limits.rs`, `sizes.rs` | Transforms that never stop, and data that continues to grow |
| `dtl/tests/repeated.rs` | Transforms that run for each item |
| `dtl-syntax/tests/compatibility.rs` | Compares syntax trees with those of DTL 6, for 1,026 expressions and 20,000 random changes to them |
| `dtl-values/tests/corpus/arithmetic.jsonl` | 3,700 calculations, with results from Python |
| `dtl-cli/tests/js_tool.rs` | Compares the `dtl` command with that of DTL 6 |
| `dtl-c/tests/interface.c` | Uses all parts of the C interface |

[`conformance/`](../conformance/README.md) has the transforms that all packages must pass.
