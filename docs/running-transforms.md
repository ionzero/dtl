# How to run transforms in a program

This page is about the parts that are the same in all languages. The names of functions
and settings can be slightly different in each package. Refer to the documentation of your
package.

## Settings

A transform cannot change these settings. Set them for the engine, or for one run.

| Setting | Default | Function |
| --- | --- | --- |
| `time_limit` | No limit | Stops a run that takes too much time |
| `regex_time_limit` | 100 ms | Stops one regex match that takes too much time |
| `max_value_size` | 50 MB | The largest text or bytes value |
| `max_total_size` | 250 MB | The largest result, and the largest list or object during the run |
| `depth` | 50 | How many transforms can be in each other |
| `host_cache_size` | 16 MB | How much DTL keeps of the data that stays with the host |
| `timezone` | The time zone of the system | The time zone for dates that do not have one |
| `threads` | 1 | How many threads the engine can use, together with those that call it |
| `batch_size` | 1000 | How many items a thread does at a time |
| `tetchy` | Off | Gives an error when DTL cannot use a value |

**If you do not know who wrote a transform, set `time_limit`.** Many short steps together
can take a very long time. The regex limit applies to one match only.

DTL calculates a size as the bytes of the text, and 16 bytes for each value. If the input
is larger than a limit, the lists in the run can be as large as the input. The result
cannot. These limits stop data that grows out of control. They are not an exact limit on
memory. In tests, DTL stopped such transforms at between 14 MB and 1.1 GB.

## Threads

The core and the C library can use more than one thread for one run. Set `threads` to more
than 1. The other packages do not have this setting now.

- `map()`, `grep()`, `group()` and `sort_by()` divide a list if it is longer than `batch_size`.
- The result is the same as with one thread. If there is an error, that is the same also.
- The number is for the full engine. Lists in other lists, and runs at the same time, share
  the threads. If your program calls the engine on many threads, DTL adds no more.
- DTL then calls the helpers and functions of your program on several threads at the same time.
  They must be safe for that.
- A transform that uses `@all` works, but can be slower with threads.

Your program can also call one engine from many threads. This is always possible.

## Warnings

DTL can tell your program about a transform that works, but uses something that a later version
will not have. Now these are `$index` and `$all`, the old names of `@index` and `@all`. The
message contains the expression, and an engine gives each message one time.

| Language | Where the warnings go |
| --- | --- |
| `dtl` command | Standard error |
| JavaScript | `console.warn()`, or the option `warn` |
| Python | A `DeprecationWarning`, or the option `warn` |
| Go | The function that you give to `WithWarn` |
| C | The function that you give to `dtl_options_set_warn()` |
| Rust | `Options::warn` |

## Data that stays with the host

Usually, DTL makes a copy of the input before the run. This is the best method for small
data, and for data of which the transform uses most.

If the input is large and the transform uses only a small part of it, use *host control*.
The data then stays in your program, and DTL asks for each part when it is necessary. The
result is the same.

This table shows the time and memory for one million rows of four fields, in a C program:

| Transform | With a copy | With host control |
| --- | --- | --- |
| Get one field of the last row | 1.5 s, 933 MB | 0.002 s, 2 MB |
| Examine one field of each row | 3.9 s, 933 MB | 2.8 s, 50 MB |
| Use all fields of all rows | 4.5 s, 1,055 MB | 8.8 s, 179 MB |

Your program must not change the data during the run.

## Use DTL in Rust

```toml
[dependencies]
dtl-rs = "7"
```

```rust
use dtl::{Engine, Options, Value};

let engine = Engine::new();
let transform = Value::text("(: 1 + 2 :)");
let result = engine.apply(&Value::Undefined, &transform, None, &Options::default())?;
```

Set `PCRE2_SYS_STATIC=1` when you build your program. DTL then uses the PCRE2 library that
comes with it. If you do not do this, DTL can use the PCRE2 library of the system. A regex
can then have a different result on a different computer.
