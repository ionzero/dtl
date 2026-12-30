# The dtl and dtlr commands

[The README](../README.md#the-commands) tells you how to install and use the commands. This
page has the details.

## dtl

`dtl --help` shows all the options.

- `dtl` selects the input format and the output format from the file names. Use `-I` and
  `-O` to select a different format.
- The input can be JSON5, which is JSON with comments, keys without quotation marks, and
  commas at the end. Use `-s` to accept only JSON.
- `dtl` has no limits on the size of data, because it must be able to read large files. The
  limit of 100 ms for one regex match is still there.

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

All the commands of the DTL 6 `dtlr` are still there. `.shape`, `.try` and `.view` are new.
