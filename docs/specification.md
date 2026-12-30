# DTL language and core specification

Version of December 24, 2026.

## Scope and principles

DTL is a language with its own rules, implemented by one native core that C, Go and other languages share. This specification defines the language, the core’s data model and the host interface. The existing JavaScript repository is not modified by this work.

1. **DTL always runs.** An operation that makes no sense gives `undefined`. Only the cases listed under Errors stop a transform.
2. **The default makes sense, and the alternative is possible.** The default is what most people expect. Anything else is reached with an expression or a client helper, not a mode or a special case.
3. **The first argument decides.** The operation or its first argument sets the type, and the other arguments are coerced to it.
4. **Missing is not wrong.** A missing value can be skipped. A value that is present but unusable cannot.
5. **Same expression, same answer.** With the same input and engine settings, results do not depend on the host language, locale or input mode. The clock, the random source and the time zone are engine settings.

Principle 2 in practice:

| Default | Alternative |
| --- | --- |
| `length('😀')` counts characters: 1 | `length(to_bytes('😀'))` counts bytes: 4 |
| `$a < $b` compares by the type of `$a` | `num($a) < num($b)` compares as numbers |
| `sort($list)` uses the default order | `sort_by($list '(: lc($.) :)')` ignores case |
| `$price + $tax` skips a missing `$tax` | `?(exists($tax) ($price + $tax) undefined)` requires it |
| `true == "true"` is false | `member(['true' true] $val)` accepts either |
| `apply()` starts at the transform named `out` | To output a field named `out`, nest it: `{ out: { out: ... } }` |
| One regex match can take up to 100 ms | The host can change the limit |

## Values, truth and coercion

Every DTL value has one of these types.

| Type | Notes | Counts as false |
| --- | --- | --- |
| undefined | A missing value | Always |
| null | Allowed in data; reading it in an expression gives `undefined` | Always |
| boolean | `true` or `false` | `false` |
| number | Arbitrary-precision decimal; the only number type | Any zero, however it was produced |
| string | A sequence of Unicode characters | Only the empty string, so `"0"` is true |
| bytes | A sequence of values from 0 to 255 | Never |
| array | Ordered items | Never, even when empty |
| object | String keys, kept in insertion order | Never, even when empty |
| regex | A compiled pattern | Never |

Use `empty()` to test for a value with no content. `empty(0)` is false.

### Coercion

| To | Accepted | Not accepted |
| --- | --- | --- |
| number | Numbers, and strings that `num()` can read | Other strings, booleans, bytes, arrays, objects |
| string | Strings, numbers, booleans, and bytes that are valid UTF-8 | Other bytes, arrays, objects, regexes |
| bytes | Bytes, strings (as UTF-8), and arrays of whole numbers from 0 to 255 | Numbers, booleans, objects, other arrays |
| boolean | Booleans | Everything else. Conditions test truth and do not coerce |
| array | Arrays; any other single value becomes a one-item array; missing becomes `[]` | None |
| object | Objects; missing becomes `{}` | Everything else |

Coercion gives the same result as the matching helper: `num()`, `to_bytes()` or `from_bytes()`. So `$bytes & $text` equals `$bytes & to_bytes($text)`. Operators and helpers receive inputs that are already coerced, and have no special cases of their own.

`num()` reads any number written as text. The whole string must be a number; spaces around it are ignored.

| Text | `num()` gives |
| --- | --- |
| `"10"`, `"-5"`, `".5"` | `10`, `-5`, `0.5` |
| `"1e3"` | `1000` |
| `"0xff"`, `"0o17"`, `"0b101"` | `255`, `15`, `5` |
| `"12abc"`, `"1 000"`, `""` | `undefined` |

### Numbers

- Operators follow ordinary mathematics, not the limits of one language’s number type.
- Addition, subtraction and multiplication are exact.
- Division and inexact powers keep 20 decimal places or 20 significant digits, whichever is more. So `2 ^ 0.5` works, and very small answers do not become zero.
- A number can have up to 1,000 digits before the decimal point and 1,000 after it. A larger result is `undefined`, and a longer fraction is rounded.
- Division by zero, or any calculation without a finite real answer, gives `undefined`.
- The result of `%` has the sign of the left side: `-7 % 3` is `-1`.
- As text, a number is written in full, never with an exponent: `0.0000001`.
- Trigonometric and similar `math.*` helpers work in double precision and give the same result on every platform.

### JSON

Numbers are read from and written to JSON exactly, without passing through a double. JSON has no `undefined`, so an undefined field is left out and an undefined list item becomes null. Bytes are written as base64 text.

## Expressions

An expression is written between `(:` and `:)`. The DTL 6.0 grammar is the starting point, changed only where this specification says so.

### Number literals

An expression accepts these forms and no others. Text in any other form needs `num()` or a client helper.

| Form | Examples |
| --- | --- |
| Decimal | `12`, `-5`, `.5`, `2.4` |
| Exponent | `1e3`, `2.4e12`, `5e-3` |
| Hexadecimal, octal, binary | `0xFF`, `0o26`, `0b101` |

### Operators

| Operator | Rule | Missing value | Value that cannot be coerced |
| --- | --- | --- | --- |
| `+` | Adds numbers; never joins text | Skipped | `undefined` |
| `-` `*` `/` `%` `^` | Number arithmetic | `undefined` | `undefined` |
| `&` | Appends, by the type of the first value; identical to `&()` | Skipped | `undefined` |
| `==` `!=` | Coerces the right side to the left type; arrays and objects compare by content | Equal only to another missing value | Not equal |
| `<` `>` `<=` `>=` | Coerces the right side to the left type; numbers, strings only | `undefined` | `undefined` |
| `<=>` | Gives -1, 0 or 1 | `undefined` | `undefined` |
| `&&` `\|\|` | Gives one of its two values, chosen by truth | Counts as false | Does not apply |
| `!` | Reverses truth | `true` | Does not apply |
| `=~` | Tests the left side, as text, against a regex | `undefined` | `undefined` |
| `..` | Builds a list of numbers, with an optional `:step` | `[]` | `[]` |

Examples:

| Expression | Result |
| --- | --- |
| `"5" + 5` | `10` |
| `"a" + "b"` | `undefined` |
| `5 + $missing` | `5` |
| `5 + "abc"` | `undefined` |
| `[1 2] + 1` | `undefined` |
| `[1 2] & 3` | `[1 2 3]` |
| `"n" & 3` | `"n3"` |
| `"a" <=> "B"` | `1` |
| `"9" >= 18` | `true`, because the left side is text |
| `num("9") >= 18` | `false` |

### Appending with &

- **String, number or boolean first:** the result is text.
- **Array first:** arrays are joined and other values are added as items.
- **Object first:** later objects are merged at the top level, and a later key wins. A string adds a key whose value is that string.
- **Bytes first:** the others are coerced to bytes and appended.

### Equality of arrays and objects

- An array equals only another array, and an object only another object. `[1] == 1` is false.
- Their contents must match in type as well as value, so `[1] == ["1"]` is false.
- The order of keys in an object does not matter.

### Ordering

Text compares by Unicode code point, one character at a time.

`sort()` orders by the comparison it is given. A comparison that gives `undefined` counts as equal, and equal items keep their original order. Without a comparison, `sort()` uses a default order that works for any mix of values:

1. Numbers, in numeric order
2. Text, in code point order
3. Everything else, in its original order
4. Missing values

Numeric strings sort as text. To sort them as numbers, use `sort_by($list '(: num($.) :)')`. `sort_by()` applies the same default order to the values it extracts.

### Precedence

From tightest to loosest:

1. Parentheses, helper calls, variables and `!`
2. `^`, grouping from the right
3. `*` `/` `%`
4. `+` `-`
5. `&`
6. `..`
7. `==` `!=` `<` `>` `<=` `>=` `<=>` `=~`
8. `&&`
9. `||`

The transform arrow shares level 6. Operators on one level read left to right unless noted, so `7 > (2+3) == true` means `(7 > 5) == true`.

### Variables

- `$name.field` reads by path, and `$.` is the whole input.
- `$list[-1]` counts from the end.
- `$o['a.b']` reads a key that contains a period.
- `@name` reads an internal value, such as the current index inside a helper.
- A path through missing data gives `undefined`.

Two forms use a computed key:

- `$data[$keys]` follows each key in turn when `$keys` is a list.
- `$data[['a.b.c']]` reads a path written as text. `\.` stands for a period inside a key.

Paths reach only data. Properties of the host language, such as `.length` on a list, are not visible; use `length()`.

### Grammar details

These rules settle cases that the DTL 6.0 grammar rejected or read in a surprising way.

| Rule | Example |
| --- | --- |
| A slash is division unless it has space before it and reads as a regex | `20/2/5` is `2`; `replace($a /x/ 'y')` passes a regex |
| `&` followed directly by `(` is the helper; with a space it is the operator | `&($a 3)`, `'a' & (1 + 2)` |
| Other operators may touch a parenthesis | `2 *(3 + 4)` |
| A path after parentheses or a helper call starts with `.` or `[` | `($a -> name).total`, `first($list).id` |
| Such a path directly follows the bracket; after a space it is a separate value | `f($a).3` is a field, `f($a) .3` is followed by the number 0.3 |
| Braces must be balanced, and are never bare text | `{$pairs}` builds an object |
| Arrows chain from left to right | `$a -> one -> two` |
| A range cannot end in another range | `1..2..3` is an error |
| The `~` operator is removed; it failed whenever it ran in 6.0 | `=~` is unaffected |
| Brackets and similar constructs can nest 100 deep | Deeper expressions are a parse error |
| A sign can only be part of a number | -5 is valid; -$a is an error, and (0 - $a) changes the sign |

## Helpers and transforms

The core provides the 116 helpers in DTL 6.0, with their aliases. It adds one, tz\_offset(). 44 of them are `math.*`. The 6.0 helper reference remains the description of each one, except where this specification changes the behavior.

### How a helper is called

A helper can have a separate function for each type of first argument, one for any type (`*`), or both.

1. The core finds the helper by name when the call is reached, not when the expression is parsed.
2. The arguments are evaluated, except for helpers that evaluate their own, such as `?()`, which runs only the branch it needs.
3. The function for exactly the first argument’s type runs, if there is one. Null counts as undefined.
4. Otherwise the `*` function runs, if there is one.
5. Otherwise the first argument is coerced to a type the helper has a function for, trying them in the order they were registered.
6. If nothing fits, the call gives `undefined`. For example, `lc($missing)` is `undefined`.

### Rules shared by the built-in helpers

- **Text built from parts:** `join()`, `template()` and `sprintf()` treat a missing part as empty. A part that cannot be text, such as an object, makes the result `undefined`.
- **Unreadable input:** invalid JSON, dates, URL encoding, hash methods and UUID namespaces give `undefined`.
- **Positions:** a negative position counts from the end in `substr()`, as it does in `slice()`.
- **Rounding:** a half rounds away from zero.
- **`math.max()`, `math.min()` and `math.hypot()`:** missing values are skipped, and an unusable value gives `undefined`.
- **Dates:** a date that does not give its own zone is in the default time zone. See Time zones.
- **Lists:** a helper that needs a list reads bytes as a list of numbers.
- **Client helpers:** an exception in one stops the transform, with an error that names the helper.

### Time zones

`strftime(format time [offset])` takes an offset, not a zone name. `tz_offset(zone [time])` turns a name into an offset, in minutes ahead of UTC:

`strftime('%F %T' $time fne(tz_offset('America/Denver' $time) 0))`

- **The offset depends on the time.** Denver is -420 in winter and -360 in summer. Without a time, `tz_offset()` gives the offset for now.
- **An unknown zone gives `undefined`,** and `fne()` chooses the fallback. `||` would also replace an offset of 0.
- **Without an offset argument,** `strftime()` uses the default zone, which is `@timezone`. The host can set it on the engine or for one run. Otherwise it is the server’s zone.
- **An offset argument that is missing or unusable** gives `undefined`. It never means the default zone.
- **`tz_offset()` is the only place that looks up a zone.** A host can register its own, and the default zone then uses it too.
- **A host that sets a default zone that cannot be found** gets an error at once.

### Client helpers

A host application can register its own helpers at any time before they are reached, written in the host’s language. They use the same registry and rules as built-in helpers.

Registering a name that already exists adds to that helper: a function for the same type is replaced, and the others stay. Each registration declares:

- its name and any aliases
- a function for each type of first argument, or one for any type
- its syntax, return value and description

### The apply call

A transform is usually an object that mirrors the shape of the output. `apply(input, transforms, name, options)` runs either a full transform or a single expression:

| `transforms` | What runs |
| --- | --- |
| A string | That one expression |
| An object with an `out` key | `out`; the other keys are transforms it can use |
| An object without an `out` key | The object itself |
| Any object, with `name` given | The named transform, or `name` itself if it is an expression |

Parsing and caching happen inside `apply()`.

### Transforms

- A transform is a string, array or object. Values are processed; object keys are copied as they are.
- Helpers such as `map()` and `grep()` take a transform as an argument: an expression string or the name of another transform.
- Inside them, `$item`, `@index` and `@all` hold the current item, its index or key, and the whole collection. The old names `$index` and `$all` still work, but are deprecated: the host gets a warning, and a later version will not have them.
- `map()` on an object visits keys in code point order. `keys()` returns them in insertion order.

### Order of work

A helper that runs a transform on each item, such as `map()`, `grep()`, `group()` or `sort_by()`, gives its results in the order of the items. It does not promise to do the work in that order, or one item at a time, so a client helper must not depend on what an earlier item did. `reduce()`, `chain()` and `repeat()` do go step by step, because each step uses the one before.

- **Errors:** if several items would stop the transform, the error is that of the first one in the list.
- **`debug()`** may show items in another order.
- **Threads:** an engine uses one thread for each run, unless the host sets `threads`. Then `map()`, `grep()`, `group()` and `sort_by()` divide a list that is longer than `batch_size`. The result, and which error is reported, are the same either way. Only `debug()` can show items in another order.

The short form `$data -> name` applies a transform to a value. The right side can be a transform name or an expression string, and `->` applies to the whole arithmetic expression on its left: a sum is added up first, then transformed.

### Regular expressions

A regex is a PCRE2 regex, everywhere and always. There is one dialect, and PCRE2’s own documentation describes it. Lookahead, lookbehind and backreferences are included.

- The flags are `g`, `i`, `m`, `s`, `u` and `y`. Text is always Unicode, so `u` changes nothing.
- Successive matches are found as Perl finds them.
- The core includes its own copy of PCRE2, so results do not depend on the version a system has.

### Limits

The host can set these on the engine, or for one run. A transform cannot change them. They are reasonable controls, not a guarantee: no setting can stop every possible overload.

| Setting | Default | Stops |
| --- | --- | --- |
| `regex_time_limit` | 100 ms for one match | One pattern that runs away |
| `time_limit` | Off | A whole `apply()` that takes too long |
| max\_value\_size | 50 MB | One string or bytes value that grows too large |
| max\_total\_size | 250 MB | A result that is too large, or any list or object built on the way |

Many quick matches are not a runaway, so there is no limit on regex time in total. A host that runs transforms from people it does not trust should set `time_limit`.

Size counts the bytes of text, and 16 for each value. Data used twice counts twice, because a result is a complete copy. If the input is larger than a limit, data on the way may be as large as the input, so filtering a large input works. The result gets no such room.

Reaching a limit is an error, not `undefined`, so it is never mistaken for a pattern that did not match.

## Errors, tetchy mode and validation

Only these cases stop a transform. Everything else returns a value or `undefined`.

| Error | When |
| --- | --- |
| Parse error | An expression is malformed, including a nested one reached at run time |
| Invalid regex | A malformed regex written in an expression is reached. `regex()` gives `undefined` instead |
| Unknown helper | A call to an unregistered helper is reached |
| Time limit | One regex match, or the whole run, takes longer than the settings allow |
| Safety limit | Nesting is too deep (the limit is 50 for nested transforms by default, and 500 for data), a range has more than 1,000,000 items, data is larger than a size setting allows, or PCRE2 needs too much memory |
| Host failure | The host could not supply data, for example after a lost connection |
| Tetchy failure | Tetchy mode is on and one of its checks fails |

### Tetchy mode

Tetchy mode is off by default. When it is on, two more things stop the transform:

- a value is present but cannot be coerced to the type needed
- a path goes through a missing value

Coercion that succeeds is allowed. A missing value on its own is not a failure.

### Validation

A host can validate a stored transform without running it. Validation walks the whole transform and returns:

- **Errors:** each expression or regex that is malformed, with its location. This includes `(: ... :)` strings nested inside expressions.
- **Warnings:** helpers that are not registered. These never make a transform invalid, because the host may register them later.
- **Helpers used:** the full list of names.

Expressions assembled from data at run time cannot be validated in advance.

## Input data and results

The caller chooses how input reaches the core, and expressions behave the same either way. `local` is the default.

|  | `local` | `host_control` |
| --- | --- | --- |
| Input | Copied into the core once | Stays with the host and is read on demand |
| Memory | Full copy of the input, plus the result | Result, working lists and a limited cache |
| Up-front cost | Grows with input size | Almost none |
| Cost per read | Very low | A call to the host, unless cached |
| Best when | Data is small or mostly read | Data is large and few fields are read |

### Inside a run

- Values that DTL creates are always `local`.
- A `local` value can refer to an input item without copying it. `grep()` on a large array therefore builds a list of references.
- Values never change once created, so they can be shared.
- The difference between a `local` value and an input reference is hidden inside the values module. Operators and helpers do not see it.

### Rules for host\_control

- The input must not change during a run, and must stay available until it ends.
- Missing data is reported as missing, and becomes `undefined`.
- A failure to read stops the transform with a host failure. It is never taken for missing data.
- The core caches what it reads, up to a size limit. When the cache is full it drops older values and asks again. The cache is emptied after each run.
- The cache holds 16 MB unless the host sets another size. What was used least lately is dropped first.
- Data can be up to 500 levels deep. This also stops data that contains itself.

### Results

A result is always a complete copy. It never refers to the input, whichever input mode was used.

## Core architecture and host interface

The core is written in Rust and exposes a C interface. Bindings translate data and calls, and contain no DTL rules.

*Diagram: All DTL behavior lives in one core (core architecture)*

C and C++\
Go binding\
Other bindings\
Command-line tool\
C interface · Parse, validate, apply, register helpers, supply data\
Rust core\
Syntax · Grammar, syntax tree, validator\
Expressions · Operators and helper calls\
Transforms · Builds the output; provides apply()\
Values · Types, coercion, tetchy, local and host\_control\
Helpers · One registry for built-in and client helpers\
Specification and conformance corpus · Define correct behavior and test the core

### Layers

| Layer | Job | In the JavaScript library |
| --- | --- | --- |
| Syntax | Expression text to syntax tree | `dtl-expression-syntax.peg` |
| Expressions | Syntax tree and data to a value; owns operators and helper calls | `DTL-expressions.js` |
| Helpers | Built-in and client helpers | `dtl-builtins.js` and the math, bytes and crypto files |
| Transforms | Walks a transform, runs its expressions and builds the output; provides `apply()` | `DTL.js` |

Helpers such as `map()` need to run transforms. They are handed a function that does this, so the helper layer does not depend on the transform layer.

### Design rules

- **Syntax stands alone.** Editors and storage steps can validate without the evaluator. The grammar is ported to a Rust PEG parser, with caching to keep parsing time under control.
- **Coercion lives in one place.** Every operator and helper uses it, and tetchy mode acts there.
- **Parsed expressions never change.** They can be cached and shared between threads.
- **Host failures stay contained.** A fault in the core is returned as an error, and never crosses the C interface as a crash.
- **The host supplies the clock, random source, time zone and debug output.** This makes the helpers that use them testable.

### Reading host\_control data

The host answers two questions. Each gives a path from the top of the input, such as `rows`, 5123, `name`, so the core never holds a host pointer.

| Question | Answer |
| --- | --- |
| Read: what is at this path? | A value, nothing, “an array of this length” or “an object” |
| Keys: what are the keys of this object? | The keys, in order |

A host can also answer a read with a whole array or object. Nothing inside it is then asked for, which suits small records.

Reading everything this way is slower than copying it in. In a test with a million rows of four fields, reading one field took 0.002 seconds, against 1.5 for a copy. Using every field took 8.8 seconds, against 4.5.

### Go

The first Go binding uses cgo. If its build requirements are a problem, the same core can be compiled to WebAssembly and run in a Go runtime without cgo.

### Repository and build order

One new repository holds this specification, the corpus, the core, the C interface, the command-line tool and the Go binding. A change in behavior and its tests are then made together. Source files stay under about 200 lines.

1. Syntax: expression text to syntax tree, plus the validator
2. Values and coercion, with `local` input
3. Expressions and operators
4. Helpers
5. Transforms and `apply()`
6. C interface and `host_control` input
7. Go binding

The corpus is sorted alongside step 1, and each later step is checked against it.

## Conformance corpus

An implementation conforms when it passes the shared corpus, in both input modes. The corpus is JSON, so any language can run it.

The starting material was recorded from the DTL 6.0 test suite:

- 951 distinct transform calls, each with its input, options and result
- 1,026 expressions with their syntax trees

Each recorded case is sorted into one of three groups:

1. **Keep:** the 6.0 result is correct.
2. **Changed:** the expected result is replaced, with a reference to the rule that changed it.
3. **Not fixed:** the result depends on the clock or random values. The test supplies those values.

### Compatibility with 6.0

This is a new major version. The target is that at least 95% of the recorded cases keep their 6.0 result. Every case that differs must be a deliberate change, listed under Changes from DTL 6.0.

Cases to add:

- every operator with every pair of value types
- every helper with a missing and an unusable first argument
- each error in the Errors table; only 8 recorded cases expect one
- `first`, `escape`, `bignumber_clean`, `math.rand` and `math.random`, which appear to have no coverage

## Changes from DTL 6.0

Most changes remove JavaScript behavior that was never part of the language design.

| Case | DTL 6.0 | This specification |
| --- | --- | --- |
| `?((5 - 5) "yes" "no")` | `"yes"` | `"no"` |
| `"a" + "b"` | `"ab"` | `undefined` |
| `[1 2] + 1` | `"1,21"` | `undefined` |
| `"a" / 1` | `"a/1"` | `undefined` |
| `1 / 0` | Infinity | `undefined` |
| `2 ^ 0.5` | Throws | The square root of 2 |
| `num("1e3")` | `1` | `1000` |
| `num("0xff")` | `0` | `255` |
| `num("12abc")` | `12` | `undefined` |
| `[1 2] & 3` | `"1,23"` | `[1 2 3]` |
| `$bytes & $text` | Text | Bytes |
| `1 + 2 & "a"` | `"12a"` | `"3a"` |
| `false && false \|\| true` | `false` | `true` |
| `7 > (2+3) == true` | Read as `7 > (5 == true)` | Read as `(7 > 5) == true` |
| `$text =~ /b/ && $n` | Throws | Works as written |
| `"a" <=> "B"` | `-1` | `1` |
| `"10" < 9` | `false` | `true`; use `num()` for numbers |
| `true == 1` | `true` | `false` |
| `sort([3 1 20 10])` | `[1 10 20 3]` | `[1 3 10 20]` |
| `length('😀')` | `2` | `1` |
| `lc($missing)` | Throws | `undefined` |
| Coercible argument in tetchy mode | Throws | Allowed |
| Regex lookaround and backreferences | Always available | Always available, with a time limit |
| `preserve_bytes` option | Results can share input bytes | Removed; results are always copies |
| `use_bignumber` option | Can be turned off | Removed; one number type |
| Exponent literal such as 1e3 | Parse error | 1000 |
| -$a | Joins “-” to $a as text | Parse error |
| Very small or large numbers as text | With an exponent, such as 1e-7 | Written in full |
| $list.length | The number of items | undefined; use length($list) |
| A list appended to an object | Adds fields named 0, 1, 2 | undefined |
| $bytes == \[65\] | Always false | Compares the list as bytes |
| math.round(-2.5) | -2 | -3 |
| tofixed(1.005 2) | 1 | 1.01 |
| math.max(1 $missing 3) | undefined | 3 |
| tail(\[1 2 3\] 0) | \[1 2 3\] | \[\] |
| segment(\[\] 2) | \[\[\]\] | \[\] |
| repeat(0 5 ...) | undefined | 5, the input |
| substr(‘hello’ (0 - 3)) | “hello” | “llo” |
| join(\[‘a’ \[1\]\] ‘-’) | “a-1” | undefined |
| `$index` and `$all` in `map()` and similar helpers | Always there | Still there, with a warning. Use `@index` and `@all` |
| An object in template() | “\[object Object\]” | undefined |
| sprintf(‘%d’ ‘x’) | “NaN” | undefined |
| replace($missing ‘a’ ‘b’) | “” | undefined |
| from\_json() of invalid JSON | “” | undefined |
| url\_decode(), regex() or uuid() with invalid input | Throws | undefined |
| strftime() with an unreadable time | Uses the current time | undefined |
| strftime() of ISO text or ‘now’, with no offset | Shown in UTC | Shown in the default zone, like any other time |
| strftime(‘%j’) on 1 January | 000 | 001 |
| strftime() with an offset that turns out to be missing | Uses the server’s time zone | undefined |
| /abc$/ on text ending in a newline | Does not match | Matches, as in Perl; \\z is the very end |
| \\u00e9 in a regex | The character é | Invalid; write \\x{e9} |
| \[^\] and \[\] in a regex | Any character, and none | Invalid; write \[\\s\\S\] and (?!) |
| a{,2} in a regex | That exact text | Up to two |
| Lookbehind of any length, such as (?<=a.\*)b | Allowed | Invalid; it can be up to 255 characters long |

**Highest migration risk:** transforms that compare form or CSV text with numbers. `"9" >= 18` changes from false to true, with no error. Before switching, run production transforms through both versions and compare the results.
