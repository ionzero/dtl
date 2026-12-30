# Plans

What has been decided for later versions, and is not there yet. The specification says
how DTL works now.

## 7.1: threads in more languages, and exceptions

### Threads

The core, the C library and the `dtl` command can use threads now. Next are:

- **Python and Go.** The settings are the same. The helpers that a program adds are then called
  on several threads at the same time, and in Python only one of them can run at a time.
- **Lists in `sort()` with a comparison.** Its parts can be sorted at the same time.

JavaScript stays on one thread, because WebAssembly has no threads there.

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

- **DTL 6 in plain JavaScript** remains for pages where size matters most: `dtl-js` 7 is
  ten times as large. It should be checked against this version.

## Not planned

The `dtl` command is for the usual cases: data comes in at one end, and the result comes
out at the other. It does not need what other programs do already.

- **Compressed files:** use `zcat data.gz | dtl ...`.
- **Parquet, Excel and other databases:** use a short script with one of the packages.
- **Changing or deleting rows in a database:** the same.
