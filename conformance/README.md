# Conformance

Transforms with the results they must have. Every implementation of DTL runs them, in
whatever language, which is what keeps them all the same.

`cases.jsonl` was recorded from DTL 6.0. The people, addresses and links in it are made
up. Each line has:

| Field | Meaning |
| --- | --- |
| `input`, `transforms` | What was given to `apply()` |
| `name` | The transform to start at, if it is not `out` |
| `tetchy` | True if that option was on |
| `result` | What came out |
| `error` | Instead of `result`: the transform stopped with an error |

`changed.json` lists the expressions that intentionally give something else now, and
why. `now` is the new result, `error`, or `varies` if every run is different.

What JSON cannot hold is written as an object: `{"$t": "undef"}` is undefined,
`{"$t": "num", ...}` is NaN or infinity, `{"$t": "big", "v": "123"}` is a large whole
number, `{"$t": "bytes", "v": [1, 2]}` is bytes, and `{"$t": "regex", "v": ["a+", "i"]}`
is a regex.

Numbers are compared as 64-bit floating point, because 6.0 had no others. Null,
undefined and a missing field count as the same. The time zone is America/Denver.
