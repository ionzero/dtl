# The dtl and dtlr commands

[The README](../README.md#the-commands) tells you how to install and use the commands. This
page has the details. `man dtl` and `man dtlr` explain all the options and commands, with
examples.

## dtl

`dtl --help` shows all the options.

- `dtl` selects the input format and the output format from the file names. Use `-I` and
  `-O` to select a different format.
- The input can be JSON5, which is JSON with comments, keys without quotation marks, and
  commas at the end. Use `-s` to accept only JSON.
- `dtl` has no limits on the size of data, because it must be able to read large files. The
  limit of 100 ms for one regex match is still there.

### SQLite

- `-t TABLE` reads a table, and `-q QUERY` reads the result of a query. `dtl` cannot change
  the database that it reads.
- `-o FILE.db -T TABLE` adds the results to a table. It adds all the rows, or none if there is
  an error. It never changes or removes rows.
- If the table is not there, `dtl` makes it. The columns have no type, so each value stays as
  it is.
- A result that is `undefined` adds no row.

### Threads

`-j 8` uses 8 threads, and `-j auto` uses one less than the number of processors. Without
`-j`, `dtl` uses one thread. The output is always the same.

- The threads divide the records. They also divide long lists in a record, when `map()`,
  `grep()`, `group()` or `sort_by()` processes them.
- `--batch-size` is the number of records or items that a thread does at a time. The default is
  1000. A list that is not longer is not divided. If each item needs much work, use a smaller
  number.
- `reduce()` cannot use threads, because each step needs the result of the step before it.
- A transform that uses `@all` works, but can be slower with threads. Use `segment()` to divide
  the list, if the transform needs only a part of it.

### Old names

`$index` and `$all` are the old names of `@index` and `@all`. They still work, but a later version
of DTL will not have them. `dtl` writes a warning with the expression to standard error, one
time for each expression. `dtl --validate` finds them also.

### Check a transform

`dtl --validate FILE` checks a transform and does not run it. The exit code is 0 if the
transform is correct, and 1 if it has an error. A helper that DTL does not know gives a
warning, and not an error, because a program can add its own helpers.

### Differences from the dtl command of DTL 6

The options are the same. The output is also the same, but not in these conditions:

| Condition | DTL 6 | DTL 7 |
| --- | --- | --- |
| Large numbers, and numbers with many digits | Rounded to approximately 16 digits | Exact. A division keeps 20 decimal places |
| Object keys that are whole numbers | Go to the start of the object | Stay in their position |
| `true` and `false` in CSV | `1` and no text | `true` and `false` |
| `-C` with a list of objects | One row of JSON | One row for each object |
| `-O` with standard input and no `-I` | Ignored | Obeyed |
| `-p file.json` | Uses the file name as the size | Uses 4 spaces, and reads the file |
| CSV with an empty line | Stops, with no output | Ignores the line |
| CSV with a byte order mark | The mark is part of the first name | Removes the mark |
| A list or an object in a line of plain text | `2,3` or `[object Object]` | JSON |
| Unknown options, and errors in the input | Frequently ignored, with exit code 0 | An error |
| YAML on a terminal | A summary in color | YAML |
| `--init` | Loads JavaScript | Not available |

## dtlr

`dtlr data.json` loads a file. It can read all the formats that `dtl` can read.

| To | Do this |
| --- | --- |
| See the result of an expression | Type the expression. Tags are not necessary |
| Continue on the next line | Press Enter while a bracket or a quotation mark is open |
| Complete a field name or a helper name | Press Tab |
| See the fields of the data, with their types | Type `.shape` |
| Use a result as the new input | Type `.use` |
| Load a file with transforms | Type `.import` and the file name |
| Learn about a helper | Type `.help` and its name: `.help map` |
| Learn about a subject | Type `.help paths`, or `.help` to see all the subjects |
| Stop an expression | Press Ctrl-C |
| Leave | Press Ctrl-D |

`dtlr` saves the lines that you type in `~/.dtlr_history`. If they can contain sensitive data,
use `dtlr -H`, or set `DTLR_HISTORY_FILE` to an empty value. Then the lines are available
only during the session.

All the commands of the DTL 6 `dtlr` are still there. `.shape`, `.try` and `.view` are new.
