# Plans

What has been decided for later versions, and is not there yet. The specification says
how DTL works now.

## 7.1: threads and exceptions

### Threads

Large lists are divided, and the parts are transformed at the same time.

- It is off unless the host turns it on, in the library and in the `dtl` command.
- There are two settings, and one without the other is an error: how many threads, and
  how many items are in each part. A list that fits in one part is not divided.
- The number of threads can be `auto`: the available cores less one, and at least one.
  Limits on a container count as fewer available cores.
- It applies to helpers that run a transform on each item, such as `map()`. For JSON lines
  and CSV files, `dtl` also reads and writes the parts on those threads.
- The result is the same as without threads, and in the same order.

### Exceptions

One bad item out of many does not have to end the work.

- It is for each item, with or without threads: a line that is not valid, a limit, a client
  helper that fails, or anything that tetchy mode refuses.
- A mistake in the transform itself, such as an expression that cannot be parsed, stops
  everything, because it would fail for every item.
- The library gives the result and a list of exceptions. The item is `undefined` in the
  result, so that the others keep their positions.
- The `dtl` command goes on after an exception, says at the end how many there were, and
  has an exit code of its own for it. `--exceptions file` writes the number of each item,
  the reason and the item itself. `--abort-on-error` stops at the first one instead.

## After that

- **SQLite in the `dtl` command.** It reads a table or a query. It can also write to a
  table, but only to add new rows, and either all of them or none.
- **DTL 6 in plain JavaScript** remains for pages where size matters most: `dtl-js` 7 is
  ten times as large. It should be checked against this version.

## Not planned

The `dtl` command is for the usual cases: data comes in at one end, and the result comes
out at the other. It does not need what other programs do already.

- **Compressed files:** use `zcat data.gz | dtl ...`.
- **Parquet, Excel and other databases:** use a short script with one of the packages.
- **Changing or deleting rows in a database:** the same.
