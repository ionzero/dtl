# Conformance

This folder has transforms and their correct results. Each DTL package runs them, and thus all
packages have the same behavior.

## cases.jsonl

We recorded these transforms from DTL 6. The people, addresses and links in them are not real.
Each line has these fields:

| Field | Contents |
| --- | --- |
| `input`, `transforms` | The arguments of `apply()` |
| `name` | The transform to start with, if it is not `out` |
| `tetchy` | `true` if this option was on |
| `result` | The result |
| `error` | There is no `result`, because the transform stopped with an error |

## changed.json

This file has the expressions that have a different result in DTL 7, and the reason. `now` is the
new result. It can also be `error`, or `varies` if the result is different each time.

## Values that JSON does not have

| In the file | Value |
| --- | --- |
| `{"$t": "undef"}` | `undefined` |
| `{"$t": "num", ...}` | NaN or infinity |
| `{"$t": "big", "v": "123"}` | A large number |
| `{"$t": "bytes", "v": [1, 2]}` | Bytes |
| `{"$t": "regex", "v": ["a+", "i"]}` | A regex |

## How to compare results

- Compare numbers as 64-bit floating point numbers. DTL 6 had no other numbers.
- `null`, `undefined` and a field that is not there are equal.
- Set the time zone to `America/Denver`.
