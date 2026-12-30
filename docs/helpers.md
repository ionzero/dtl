# Helpers

This page shows all the helpers of DTL. `dtlr` shows the same information: type `.help` and
the name of a helper.

In the syntax of a helper, square brackets show an argument that is not always necessary. The
brackets are not part of the expression.

A program can add its own helpers. Refer to the documentation of your DTL package.

`docs/make-helpers.py` makes this page. Do not change it here.

## Choosing

### ?

```
?( condition trueexpression falseexpression )
```

Evaluates only the expression that the condition selects.

**Result:** One of the two expressions

| Example | Result |
| --- | --- |
| `?(2 > 1 'yes' 'no')` | `"yes"` |
| `?($missing 'yes' 'no')` | `"no"` |

### fne

```
fne( $item1 $item2 $item3 ...)
```

The fne (First Non Empty) helper returns the first non-empty item in the provided arguments. This is a useful way to obtain a piece of data from one of several places. It is especially useful when you would like to use a piece of provided input data, or use an item can be defined, but still be empty, this is much safer to use than a standard "if exists" type construct. The method for determining empty is exactly the same as the empty() helper. In the case where all arguments are empty, fne returns `undefined`

**Result:** The first non-empty item in the provided arguments

| Example | Result |
| --- | --- |
| `fne('' $missing 'found')` | `"found"` |

### derive

```
derive( $data $action_map )
```

Derive processes the provided data through the action_map given. An action map is an array of transformation pairs, where the first item in the pair is the test to perform on the data, and the second item is a transform which returns the data if the test is successful. During processing of the data, the first test which produces a true result will be used, and no further checks will be done. See the wiki (or the unit tests) for more details and examples.

**Result:** Resulting data from the $action_map provided, or undefined if no matching rule was found.

| Example | Result |
| --- | --- |
| `` derive(15 [['(: $. < 13 :)' '(: `child` :)'] ['(: $. < 20 :)' '(: `teen` :)']]) `` | `"teen"` |

### exists

```
exists( $value )
```

Whether there is a value at all.

**Result:** A boolean

| Example | Result |
| --- | --- |
| `exists($missing)` | `false` |
| `exists(0)` | `true` |

### empty

```
empty( $value )
```

True for a missing value, and for text, lists and objects with nothing in them.

**Result:** A boolean

| Example | Result |
| --- | --- |
| `empty('')` | `true` |
| `empty([])` | `true` |
| `empty(0)` | `false` |

### typeof

```
typeof( $value )
```

One of undefined, boolean, number, string, bytes, array, object or regex.

**Result:** The name of a type

| Example | Result |
| --- | --- |
| `typeof([])` | `"array"` |
| `typeof('a')` | `"string"` |
| `typeof($missing)` | `"undefined"` |

## Every item

### map

```
map( $input_data $transform [ $extra ])
```

The `map()` helper applies the given $transform to each item in $input_data and returns the result. The $transform argument may be an inline transform in DTL tags, such as `(: $item :)` or may be the quoted name of another transform in the transform object currently being processed. The transform is provided the current item, the current index from the input data, and the complete input_data as $item, @index and @all respectively. The $extra data, if provided, is also available in the transform as $extra. The result of map is an array containing the result of applying the transform to each item in the input.

**Result:** An array containing the results of applying $transform to each $item in $input_data.

| Example | Result |
| --- | --- |
| `map([1 2 3] '(: $item * 10 :)')` | `[10,20,30]` |
| `` map({('a' 1) ('b' 2)} '(: $index & `=` & $item :)') `` | `["a=1","b=2"]` |

### grep

```
grep( $array_or_object $search_transform [ $value_transform ] [ $extra ] )
```

Returns an array or object containing all the items in $array_or_object that match the $search_transform. The $search_transform receives each $item in turn and should return true or false on whether the item should be included in the result. If true, by default the item is placed into the resulting array. If, however, a $value_transform is provided, the $item is provided to the $value_transform and the value returned from $value_transform is placed into the results instead. The $extra data, if provided, is also available in the transform as $extra.

**Result:** An array containing all the items that match $search_transform

| Example | Result |
| --- | --- |
| `grep([1 5 9] '(: $item > 3 :)')` | `[5,9]` |
| `grep([1 5 9] '(: $item > 3 :)' '(: $item * 2 :)')` | `[10,18]` |

### first

```
first( $array [ $transform ] )
```

Returns the first item in the provided array that $transform returns true for. The default for $transform is "(: !empty($item) :)" - so by default first() returns the first non-empty item in the provided array.

**Result:** The first item in the array that matches the condition

| Example | Result |
| --- | --- |
| `first([1 5 9] '(: $item > 3 :)')` | `5` |

### reduce

```
reduce( $input_data $transform [$memo])
```

The `reduce()` helper applies the given $transform to each item in $input_data and returns the result. The $transform argument may be an inline transform in DTL tags, such as `(: $item :)` or may be the name of another transform in the transform object currently being processed. The transform is provided the current item, the current index from the input data, and the complete input_data as $item, @index and @all respectively. It is also provided $memo, which is the result of the previous transform application. The first time through, $memo will contain the value provided to the helper as $memo (or undefined if none is provided). The result of reduce is the value returned by the final application of the transform.

**Result:** The result of applying $transform to each item in $input_data.

| Example | Result |
| --- | --- |
| `reduce([1 2 3] '(: $memo + $item :)' 0)` | `6` |

### group

```
group( $items $bucket_name_transform [ $value_transform ] )
```

Returns an object containing the values provided grouped into named buckets. The bucket an item goes into is based on the $bucket_name_transform provided. The $bucket_name_transform receives each item in turn and should return the name of the bucket that item belongs to. The $value_transform argument is optional and when provided will allow you to put a calculated value into the resulting group, rather than the input value. The $value_transform receives the item and should return the value to be stored.

**Result:** An object containing groups of values, grouped by the results of $bucket_name_transform

| Example | Result |
| --- | --- |
| `` group([1 2 3 4] '(: ?($item % 2 `odd` `even`) :)') `` | `{"odd":[1,3],"even":[2,4]}` |

### sort

```
sort( $array $comparison )
```

The `sort()` helper takes an array and sorts it according to the results of `$comparison` which can be a DTL expression or transform. The comparison is provided an object containing an `$a` item and a `$b` item and should evaluate to a positive value if `$a` should be sorted after `$b`, a negative value if `$a` should be sorted before `$b` or 0 if `$a` and `$b` are equal for the purposes of sorting. Note that the `$comparison` may be arbitrarily complex and may compare multiple elements to arrive at the result.

**Result:** A new array containing elements from the input array sorted according to the comparison expression provided.

| Example | Result |
| --- | --- |
| `sort([3 1 'b' 2 'a'])` | `[1,2,3,"a","b"]` |
| `sort([3 1 2] '(: $b <=> $a :)')` | `[3,2,1]` |

### sort_by

```
sort_by( $array $extractor )
```

The `sort_by()` helper takes an array and sorts it according to the results of `$extractor` which can be a DTL expression or transform. The `$extractor` transform is given each value from the array in turn, and should result in the value to be used when sorting the array. This is especially useful in sorting arrays of objects by a certain field in the object. The `$extractor` should simply evaluate to the value to sort by.

**Result:** A new array containing elements from the input array sorted according to the value returned by $extractor.

| Example | Result |
| --- | --- |
| `sort_by([{('n' 2)} {('n' 1)}] '(: $n :)')` | `[{"n":1},{"n":2}]` |

## Lists

### length

```
length( $value )
```

Counts characters, bytes, items or keys. A missing value counts 0, and others 1.

**Result:** A number

| Example | Result |
| --- | --- |
| `length('hello')` | `5` |
| `length([1 2 3])` | `3` |

### head

```
head( $array $n )
```

The `head()` helper returns the first $n items in the given array

**Result:** An array containing the first $n items in the given array.

| Example | Result |
| --- | --- |
| `head([1 2 3 4] 2)` | `[1,2]` |

### tail

```
tail( $array $n )
```

The `tail()` helper returns the last $n items in the given array

**Result:** An array containing the last $n items in the given array.

| Example | Result |
| --- | --- |
| `tail([1 2 3 4] 2)` | `[3,4]` |

### slice

```
slice( $array_or_bytes $begin [ $end ] )
```

The `slice()` helper returns items from `$begin` up to but not including `$end`. Negative indexes count from the end. The result has the same array or bytes type as the input.

**Result:** A new array or bytes value containing the items from $begin to $end.

| Example | Result |
| --- | --- |
| `slice([1 2 3 4] 1 3)` | `[2,3]` |
| `slice([1 2 3 4], -2)` | `[3,4]` |

### extract

```
extract( $input_data [ keys to extract ] )
```

The `extract()` helper retrieves the values in the $input_data that correspond to the keys provided. If $input_data is an object, returns a new object containing only the elements indicated. If $input_data is an array, returns a new array containing only the items corresponding to the indexes provided in the order provided.

**Result:** An array or object containing only the indexes / keys given in the extract list

| Example | Result |
| --- | --- |
| `extract(['a' 'b' 'c'] 0 -1)` | `["c"]` |
| `extract({('a' 1) ('b' 2)} 'b')` | `{"b":2}` |

### reverse

```
reverse( $array_or_string )
```

The `reverse()` helper takes an array or string, and reverses it, returning a new array or string with the elements in reversed order from the original.

**Result:** A new array consisting of the elements of the array or string provided in reversed order

| Example | Result |
| --- | --- |
| `reverse([1 2 3])` | `[3,2,1]` |
| `reverse('abc')` | `"cba"` |

### join

```
join( $array $separator )
```

Joins the items into one text, with the separator between them. The separator is a comma if none is given. Missing items are empty, and an item that cannot be text makes the result undefined.

**Result:** A string containing the elements of the array joined with `$separator`.

| Example | Result |
| --- | --- |
| `join(['a' 'b' 'c'] '-')` | `"a-b-c"` |

### segment

```
segment( $array [$group_size $start $end ] )
```

The `segment()` helper breaks the array given into sub-arrays of maximum $group_size length. If $start and $end are provided, only the elements between $start and $end in the original array are part of the resulting segments. Each sub-array will have at most $group_size elements, however, the final sub-array may have less than $group_size elements as it will contain the remainder of the elements if the $array is not evenly divisible by $group_size.

**Result:** An array of arrays, grouping $array's values into sub-arrays of length $group_size.

| Example | Result |
| --- | --- |
| `segment([1 2 3 4 5] 2)` | `[[1,2],[3,4],[5]]` |

### member

```
member( $list $item)
```

Returns true if $item equals an item of the list, as the == operator decides.

**Result:** True if $item is a member of $list

| Example | Result |
| --- | --- |
| `member([1 2 3] 2)` | `true` |

### union

```
union( $list_a $list_b)
```

The `union()` helper examines $list_a and $list_b and returns the set union, or a new list containing all the items from both lists. Note that a the resulting list will have had any duplicate values removed. Currently only works on simple data types such as strings or numbers.

**Result:** A new list containing the items from both $list_a and $list_b

| Example | Result |
| --- | --- |
| `union([1 2] [2 3])` | `[1,2,3]` |

### intersection

```
intersection( $list_a $list_b)
```

The `intersection()` helper examines $list_a and $list_b and returns the set intersection, or the items that appear on both lists. Currently only works on simple data types such as strings or numbers.

**Result:** The items that are on both $list_a and $list_b

| Example | Result |
| --- | --- |
| `intersection([1 2 3] [2 3 4])` | `[2,3]` |

### difference

```
difference( $list_a $list_b)
```

The `difference()` helper examines $list_a and $list_b and returns the set difference, or a new list containing all the items in $list_a that are not in $list_b. Currently only works on simple data types such as strings or numbers.

**Result:** A new list containing the items in $list_a that are not in $list_b

| Example | Result |
| --- | --- |
| `difference([1 2 3] [2])` | `[1,3]` |

### subset

```
subset( $list_a $list_b)
```

The `subset()` helper examines $list_a $list_b and returns true if $list_b is a subset of $list_a, in other words if every element of $list_b is also on $list_a. Currently only works on simple data types such as strings or numbers.

**Result:** True if $list_b is a subset of $list_a

| Example | Result |
| --- | --- |
| `subset([1 2 3] [1 3])` | `true` |

## Objects

### keys

```
keys( $object )
```

The keys() helper retrieves the keys present in the given object. If given an array, the indexes present will be returned.

**Result:** The keys in the $object provided

| Example | Result |
| --- | --- |
| `keys({('a' 1) ('b' 2)})` | `["a","b"]` |
| `keys(['x' 'y'])` | `[0,1]` |

### values

```
values( $object )
```

The `values()` helper obtains the values from the given $object and returns them in an array. If an array is provided instead of an object, the array is returned, as it is already a list of values. If you provide a scalar value (something not an array or an object) `values()` will return an array containing the single value passed in. Note that in all cases, there is no guaranteed ordering in the provided results.

**Result:** An array containing the values extracted from the passed `$object`

| Example | Result |
| --- | --- |
| `values({('a' 1) ('b' 2)})` | `[1,2]` |

### pairs

```
pairs( $object )
```

The `pairs()` helper extracts the keys and values in the given object and returns an array of key / value pairs. These pairs can be manipulated and an object can be reconstructed using the `{}` object creation operator. See also `flatten()`

**Result:** An array of arrays containing the key/value pairs for all elements in the object provided.

| Example | Result |
| --- | --- |
| `pairs({('a' 1) ('b' 2)})` | `[["a",1],["b",2]]` |

### flatten

```
flatten( $array [ $depth ] ) or flatten( $object [ $separator ] [ $prefix ] )
```

The `flatten()` helper takes either an array or an object. If given an array, the `flatten()` helper will descend into any nested arrays and return a single array composed of all of the values found. This array is constructed in depth-first order. When given an object, the `flatten()` helper creates a new object created by descending into all sub-objects and arrays in the provided object. Each value found in a sub-object is added to the new object using the full key path encoded using dot-notation (by default, if `$separator` is provided, the given separator is used in place of `.` ) This creates a single layer object while still encapsulating the original structure within the key. If provided, $prefix is added to the beginning of each top-level key. This process can be reversed for objects using the `unflatten()` helper.

**Result:** A structure representing the given nested structure flattened into a single-level structure

| Example | Result |
| --- | --- |
| `flatten([1 [2 [3]]])` | `[1,2,3]` |
| `flatten({('a' {('b' 1) ('c' 2)})})` | `{"a.b":1,"a.c":2}` |

### unflatten

```
unflatten( $object [ $separator ])
```

The `unflatten()` helper takes an object containing a single layer of key / value pairs and interprets the keys using dot-notation. It creates a new object using the nested structure encoded in the keys. If `$separator` is provided, it is used in place of `.` for the purposes of decoding the keys. This effectively reverses the result of calling `flatten()` on an object.

**Result:** A nested structure created by interpreting the keys of `$object` as dot-notation nested keys.

| Example | Result |
| --- | --- |
| `unflatten({('a.b' 1) ('a.c' 2)})` | `{"a":{"b":1,"c":2}}` |

### inject

```
inject( $object $flattened_object)
```

Merges $flattened_object into $object, returning a new object. `inject()` is designed to merge data into a deeply nested object. flattened object can be the result of calling `flatten()` on an existing object, or it can be created on the spot. The keys in the object are expected to key-paths indicating where the data is to be placed in the new object. If the provided object does not already contain the nested structure required, it will be created, replacing existing attributes if there is conflict. Handling Arrays: when a numeric key is specified in the keypath for a value and the corresponding object does not exist, an array will be created in that position. Additionally, using a `+` in a keypath where an array exists signals that the item should be appended to the existing array.

**Result:** A new object with $flattened_object merged into $object

| Example | Result |
| --- | --- |
| `inject({('a' 1)} {('b.c' 2)})` | `{"a":1,"b":{"c":2}}` |

## Text

### &

```
&( $item1 $item2 [ ... ] )
```

Does the same as the & operator. The first item decides the type of the result.

**Result:** The items appended together

| Example | Result |
| --- | --- |
| `&('a' 1 'b')` | `"a1b"` |
| `&([1 2] 3 [4 5])` | `[1,2,3,4,5]` |

### lc

```
lc( $string )
```

The `lc()` helper returns a new string containing the characters from the provided `$string` converted to their lowercase equivalents.

**Result:** A new string consisting of the characters in the passed string converted to lowercase.

| Example | Result |
| --- | --- |
| `lc('HeLLo')` | `"hello"` |

### uc

```
uc( $string )
```

The `uc()` helper returns a new string containing the characters from the provided `$string` converted to their uppercase equivalents.

**Result:** A new string consisting of the characters in the passed string converted to uppercase.

| Example | Result |
| --- | --- |
| `uc('hello')` | `"HELLO"` |

### capitalize

```
capitalize( $string )
```

The `capitalize()` helper returns a new string containing the characters from the provided `$string` with the first character converted to its uppercase equivalent.

**Result:** A new string consisting of the characters in the passed string, with the first character converted to uppercase.

| Example | Result |
| --- | --- |
| `capitalize('hello world')` | `"Hello world"` |

### substr

```
substr( $string $start [ $end ] )
```

Returns the characters from $start up to but not including $end. Negative positions count from the end, and a missing $end means the end of the text.

**Result:** A string containing the characters of the original string beginning at `$start` offset and ending at `$end` offset.

| Example | Result |
| --- | --- |
| `substr('hello' 1 3)` | `"el"` |
| `substr('hello', -3)` | `"llo"` |

### explode

```
explode( $string )
```

Returns the string as an array of single characters .

**Result:** An array of single characters representing the contents of the string provided

| Example | Result |
| --- | --- |
| `explode('abc')` | `["a","b","c"]` |

### split

```
split( $string $separator )
```

Divides text wherever the separator is found. The separator is text or a regex. Empty text as a separator divides the text into characters. Captures in a regex are included between the pieces.

**Result:** An array containing the elements of the string split according to `$regexp`

| Example | Result |
| --- | --- |
| `split('a,b,c' ',')` | `["a","b","c"]` |
| `split('a1b22c' /\d+/)` | `["a","b","c"]` |

### replace

```
replace( $string $search $replacement )
```

The replace() helper searches in $string for any occurrences of $search. The $search can be a string or a regex. To use a regex, use slashes around the search term. If a string is provided, only the first occurrance of the string will be replaced. If you wish to replace all occurrances of a string, use the regex form, providing the `g` flag. For example, to replace all occurrances of `a`, use `/a/g` as the search parameter.

**Result:** The $string provided, with occurrences of $search replaced with $replacement

| Example | Result |
| --- | --- |
| `replace('a-b-c' '-' '+')` | `"a+b-c"` |
| `replace('a-b-c' /-/g '+')` | `"a+b+c"` |
| `replace('Ada Lovelace' /(\w+)\s(\w+)/ '$2, $1')` | `"Lovelace, Ada"` |

### match

```
match( $string $search )
```

The match() helper tests the provided `$string` against the provided `$search` regular expression. It then returns an array containing the matched portions of the string. The first item in the array is the matching string, and the remaining elements contain the results of any captures in the regex. Returns an empty array if the string did not match.

**Result:** An array of the matches within the string

| Example | Result |
| --- | --- |
| `match('order 42' /(\w+)\s(\d+)/)` | `["order 42","order","42"]` |

### regex

```
regex( $pattern [ $flags ] )
```

Makes a regex from text. The syntax is that of PCRE2. The flags are g, i, m, s, u and y. An invalid pattern gives undefined.

**Result:** A regex, or undefined

| Example | Result |
| --- | --- |
| `'Hello' =~ regex('h' 'i')` | `true` |

### escape

```
escape( $string [ $characters ] )
```

Puts a backslash before special characters, so that a key containing them can be used in a path. The special character is '.' unless $characters lists others, as text or as a regex.

**Result:** The $string provided, with any occurrences of special characters prefixed with a \

| Example | Result |
| --- | --- |
| `escape('a.b')` | `"a\\.b"` |

### sprintf

```
sprintf( $formatstring [$args...] )
```

The `sprintf()` helper returns a new string formatted according to the format string provided, using the standard conventions of the `sprintf` function from the standard C library.

**Result:** Returns a string formatted according to the format string provided

| Example | Result |
| --- | --- |
| `sprintf('%05.2f\|%-6s\|%x' 3.14159 'ab' 255)` | `"03.14\|ab    \|ff"` |

### template

```
template( $input_data $template_string [ $braces ] )
```

Replaces each {expression} in the template with its result, evaluated on $input_data. $braces is a list of two other characters to use instead of { and }. A backslash before the opening one makes it plain text.

**Result:** The filled-in text

| Example | Result |
| --- | --- |
| `template({('name' 'Ada')} 'Dear {$name},')` | `"Dear Ada,"` |

## Numbers

### num

```
num( $value )
```

Reads any number written as text. The whole text must be a number.

**Result:** A number, or undefined

| Example | Result |
| --- | --- |
| `num('1e3')` | `1000` |
| `num('0xff')` | `255` |
| `num('12abc') \|\| 'not a number'` | `"not a number"` |

### tofixed

```
tofixed( $number $places [ $as_text ] )
```

Rounds to a number of decimal places. A half rounds away from zero. As text, the result always has that many places.

**Result:** A number, or text if $as_text is true

| Example | Result |
| --- | --- |
| `tofixed(3.14159 2)` | `3.14` |
| `tofixed(2 2 true)` | `"2.00"` |

### rand

```
rand( $max )
```

Returns a cryptographically strong random integer between 0 and max, exclusive.

**Result:** A cryptographically strong random integer between 0 and max

| Example | Result |
| --- | --- |
| `rand(6)` | Different each time |

### random

```
random()
```

Returns a cryptographically strong floating-point random number between 0 and 1.

**Result:** A cryptographically strong floating-point random number between 0 and 1.

| Example | Result |
| --- | --- |
| `random()` | Different each time |

### bignumber_clean

```
bignumber_clean( $data [ $as_text ] )
```

Kept for transforms written for DTL 6.0, where it removed arbitrary-precision numbers. Returns the data unchanged, or with every number as text if $as_text is true.

**Result:** The data

| Example | Result |
| --- | --- |
| `bignumber_clean([1 2.5] true)` | `["1","2.5"]` |

## Dates

### now

```
now( [ $seconds_only ] )
```

now() returns the current time in milliseconds since epoch. If $seconds_only is passed and is true, the return value will be seconds since epoch and any milliseconds will be discarded.

**Result:** The current time in milliseconds since epoch

| Example | Result |
| --- | --- |
| `now()` | Different each time |
| `now(true)` | Different each time |

### strftime

```
strftime( $format $time [ $offset ] )
```

Writes a time using the formats of the C function strftime(). The time can be milliseconds since 1970, 'now', an ISO 8601 date, a list such as [2012 7 1 2 30], or an object with year, month, day, hour, minutes, seconds and milliseconds. The offset is a number of minutes ahead of UTC, or text such as '+0200'. Without it, the default time zone is used, which is @timezone. If the offset is missing or cannot be used, or the time cannot be read, the result is undefined. For another zone, use tz_offset() with the same time, and fne() to choose what happens if the zone is unknown: strftime('%F %T' $time fne(tz_offset('America/Denver' $time) 0)). A list or object is in the default time zone, or in UTC if an offset is given.

**Result:** Text, or undefined

| Example | Result |
| --- | --- |
| `strftime('%F %T' now())` | Different each time |
| `strftime('%A' '2026-07-04T12:00:00Z' tz_offset('America/Denver' '2026-07-04T12:00:00Z'))` | `"Saturday"` |

### tz_offset

```
tz_offset( $zone [ $time ] )
```

Returns how many minutes ahead of UTC a time zone is, such as -420 for America/Denver in winter. The offset can change during the year, so give the $time it is for; without one, it is for now. The $time is anything that strftime() can read. A zone that is not known gives undefined. UTC is always known. To use another value then, use fne() and not ||, because 0 is a valid offset and counts as false. Put a comma before a negative number: fne(tz_offset($zone $time), -420). The names come from the time zone files of the machine. An application whose machine has none can register its own tz_offset().

**Result:** A number of minutes, or undefined

| Example | Result |
| --- | --- |
| `tz_offset('America/Denver')` | Different each time |
| `tz_offset('America/Denver' '2026-07-04T12:00:00Z')` | `-360` |
| `fne(tz_offset('No/Such/Place'), -420)` | `-420` |

## Data and codes

### to_json

```
to_json( $data [ $pretty ] [ $keep_undefined ] [ $numbers_as_text ] )
```

Writes data as JSON. $pretty can be true, 'pretty', a number of spaces, or the text to indent with. Fields that are undefined are left out unless $keep_undefined is true, which writes them as null. Bytes are written as base64. $numbers_as_text writes numbers in quotes.

**Result:** Text containing JSON

| Example | Result |
| --- | --- |
| `to_json({('a' [1 2])})` | `"{\"a\":[1,2]}"` |

### from_json

```
from_json( $json_string )
```

The `from_json()` helper parses the string provided as JSON and returns the value or object described by the JSON string

**Result:** The data, or undefined if the text is not valid JSON

| Example | Result |
| --- | --- |
| `from_json('[1, 2]')` | `[1,2]` |

### to_base64

```
to_base64( $string_or_bytes )
```

The `to_base64()` helper encodes a string or bytes value and returns the encoded base64 string.

**Result:** The result of base64 encoding the provided string or bytes value

| Example | Result |
| --- | --- |
| `to_base64('hello')` | `"aGVsbG8="` |

### from_base64

```
from_base64( $base64string )
```

The `from_base64()` helper decodes the given `$base64string` and returns the bytes value.

**Result:** A bytes value, or undefined if the string is not valid base64

| Example | Result |
| --- | --- |
| `from_bytes(from_base64('aGVsbG8='))` | `"hello"` |

### to_hex

```
to_hex( $num_or_array )
```

Returns a string containing the number or array represented as a hexadecimal string. strong random number generator.

**Result:** A string containing the number or array represented as a hexadecimal string.

| Example | Result |
| --- | --- |
| `to_hex(255)` | `"ff"` |
| `to_hex(to_bytes('hi'))` | `"6869"` |

### to_bytes

```
to_bytes( $value [ $encoding ] )
```

Converts text or a list of numbers. Encodings: utf8, hex, base64, base64url, latin1.

**Result:** A bytes value, or undefined

| Example | Result |
| --- | --- |
| `length(to_bytes('é'))` | `2` |

### from_bytes

```
from_bytes( $bytes [ $encoding ] )
```

Converts bytes to text. Encodings: utf8, hex, base64, base64url, latin1.

**Result:** Text, or undefined

| Example | Result |
| --- | --- |
| `from_bytes(to_bytes('hi'))` | `"hi"` |
| `from_bytes(to_bytes('hi') 'hex')` | `"6869"` |

### url_encode

```
url_encode( $string )
```

The url_encode() helper returns the string represented using Percent Encoding

**Result:** The string provided encoded using Percent Encoding.

| Example | Result |
| --- | --- |
| `url_encode('a b&c')` | `"a%20b%26c"` |

### url_decode

```
url_decode( $encoded_string )
```

The url_decode() helper returns the string decoded using Percent Encoding. Undoes url_encode().

**Result:** The results of decoding $encoded_string using Percent Encoding.

| Example | Result |
| --- | --- |
| `url_decode('a%20b')` | `"a b"` |

### bit_group

```
bit_group( $input, $group_length )
```

Reads the bytes of $input as one run of bits, and divides it into numbers of $group_length bits, from 1 to 32. The last is filled up with zeros.

**Result:** An array of numbers where each item represents the bits in order from the input grouped by the specified length.

| Example | Result |
| --- | --- |
| `bit_group('A' 4)` | `[4,1]` |

### remap

```
remap( $string_or_array $alphabet_or_transform )
```

Replaces each item by looking it up in $alphabet, which can be a list, an object, text whose characters are the replacements, or a transform. Text and bytes are looked up one byte at a time.

**Result:** A list, or text if $input is text

| Example | Result |
| --- | --- |
| `remap([0 2] ['a' 'b' 'c'])` | `["a","c"]` |

### hash

```
hash( $method $data )
```

Returns a hash of the data as hexadecimal text. The methods are md5, sha1, sha256 and sha512. An unknown method gives undefined.

**Result:** Text, or undefined

| Example | Result |
| --- | --- |
| `hash('sha256' 'hello')` | `"2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"` |

### scrypt

```
scrypt( $password $salt [$keylen] [$options] )
```

Derives a key from a password, as hexadecimal text. The key is 64 bytes unless $keylen says otherwise. The options are N, r, p and maxmem; N is 32768 and maxmem is 64 MB by default. Settings that are invalid or need more than 256 MB give undefined.

**Result:** Text, or undefined

| Example | Result |
| --- | --- |
| `scrypt('password' 'salt' 16 {('N' 1024)})` | `"16dbc8906763c7f048977a68f9d305f7"` |

### uuid

```
uuid([ $version ] [ $name ] [ $namespace ])
```

Makes a UUID, of version 4 unless told otherwise. Versions 1 and 4 are new each time. Versions 3 and 5 are made from a $name and a $namespace, which must itself be a UUID; without both, the result is undefined.

**Result:** A UUID string

| Example | Result |
| --- | --- |
| `uuid()` | Different each time |
| `uuid(5 'example' '6ba7b810-9dad-11d1-80b4-00c04fd430c8')` | `"7cb48787-6d91-5b9f-bc60-f30298ea5736"` |

### random_bytes

```
random_bytes( $length )
```

Returns an array of length $length containing bytes randomly generated using cryptographically strong random number generator.

**Result:** An array of bytes randomly generated using cryptographically strong random number generator.

| Example | Result |
| --- | --- |
| `random_bytes(4)` | Different each time |

### random_string

```
random_string( $template [ $charmap ] )
```

The random_string() helper produces a random set of characters based on the template provided. The $charmap is an object where each key is a single character, and the associated value is a string containing all the charcters that can be cnosen for that key character. Each character in the $template is looked up in the charmap and a random character from the charmap is chosen. The default charmap (which is used when none is provided provides the following values: "a": lowercase alphabetical characters, "A": uppercase alphabetical characters, "b": lowercase consonants, "B": uppercase consonants, "e": lowercase vowels, "E": uppercase consonants, "#": Digits 0-9, "F": hexadecimal digit (0-f), "!": punctuation mark or ".": any printable character (ASCII set). Other languages / methods are supported by providing your own character map.

**Result:** random string created using the mask and charmap given

| Example | Result |
| --- | --- |
| `random_string('aaa-###')` | Different each time |

## Running

### transform

```
transform( $input $transform [ $name ] )
```

Runs an expression, a named transform or a transform object on the input.

**Result:** The result of the transform

| Example | Result |
| --- | --- |
| `transform(5 '(: $. * 2 :)')` | `10` |

### chain

```
chain( $data $transform_chain)
```

Chain processes the provided data through the transform_chain provided. A transform chain is simply an array of transforms. The data is provided to the first transform, and the output of that transform becomes the input to the next, and so on. This allows you to describe complex data transformations in a concise way. Even when the transformation requires multiple steps to complete.

**Result:** An array of items transformed using the transform chain

| Example | Result |
| --- | --- |
| `chain(5 ['(: $. + 1 :)' '(: $. * 10 :)'])` | `60` |

### repeat

```
repeat( $count $input $transform [ $break_transform ] )
```

Runs $transform on $input, then on its own result, $count times. @iteration is the number of runs so far. If $break_transform is given, it is run on each result, and a true value stops the repetition.

**Result:** The result of the final iteration through main_transform

| Example | Result |
| --- | --- |
| `repeat(3 1 '(: $. * 2 :)')` | `8` |

### debug

```
debug( [$label] $data_item )
```

Debug, causes the value of the item to be output to the debug console. If `$label` is provided the value will be prefixed by label in the output. Has no effect on the value and simply returns what is passed unchanged. This is useful to see the values of something while it is being processed.

**Result:** Passed value

| Example | Result |
| --- | --- |
| `debug('here' 42)` | `42` |

## Math

| Helper | Function |
| --- | --- |
| `math.E()` | Returns Euler's number, e, the base of natural logarithms |
| `math.LN10()` | Returns the natural logarithm of 10. |
| `math.LN2()` | Returns the natural logarithm of 2. |
| `math.LOG10E()` | Returns the base 10 logarithm of e |
| `math.LOG2E()` | Returns the base 2 logarithm of e. |
| `math.PI()` | Returns PI, the ratio of the circumference of a circle to its diameter |
| `math.SQRT1_2()` | Returns the square root of 1/2 |
| `math.SQRT2()` | Returns the square root of 2 |
| `math.abs($number)` | Returns the absolute value of the number provided. |
| `math.acos($number)` | Returns the inverse cosine (in radians) of the provided number. |
| `math.acosh($number)` | Returns the inverse hyperbolic cosine of the provided number. |
| `math.asin($number)` | Returns the inverse sine (in radians) of the provided number. |
| `math.asinh($number)` | Returns the inverse hyperbolic sine of the provided number. |
| `math.atan($number)` | Returns the inverse tangent (in radians) of the provided number. |
| `math.atan2( $x $y )` | Returns the angle in the plane (in radians) between the positive x-axis and the ray from (0, 0) to the point (x, y) |
| `math.atanh($number)` | Returns the inverse hyperbolic tangent (in radians) of the provided number. |
| `math.cbrt($number)` | Returns the cube root of the provided number. |
| `math.ceil($number)` | Returns the ceiling, the smallest integer value not less than argument. |
| `math.clz32($number)` | Returns the number of leading zero bits in the 32-bit binary representation of the provided number. |
| `math.cos($number)` | Returns the cosine of the provided number in radians. |
| `math.cosh($number)` | Returns the hyperbolic cosine of the provided number in radians. |
| `math.exp($number)` | Returns the value of e raised to the power of the provided number |
| `math.expm1($number)` | Returns the value of e raised to the power of the provided number, subtracted by 1. |
| `math.floor($number)` | Returns the largest integer value not greater than provided number. |
| `math.fround($number)` | Returns the nearest 32-bit single precision float representation of the provided number. |
| `math.hypot( $number [$number...] )` | Returns the square root of the sum of the squares of the provided numbers. |
| `math.imul( $a $b )` | Returns the result of multiplying the provided numbers as 32 bit signed integers. |
| `math.log($number)` | Returns the natural logarithm (base e) of the number provided. |
| `math.log10($number)` | Returns the base-10 logarithm of the number provided. |
| `math.log1p($number)` | Returns the natural logarithm (base e) of 1 plus the number provided. |
| `math.log2($number)` | Returns the base-2 logarithm of the number provided. |
| `math.max($array_of_numbers)` | Returns the largest of the numbers, given as arguments or as a list. Missing values are skipped. |
| `math.min($array_of_numbers)` | Returns the smallest of the numbers, given as arguments or as a list. Missing values are skipped. |
| `math.pow( $x $y )` | Returns the result of raising x to the power of y. |
| `math.round($number)` | Returns the nearest whole number. A half rounds away from zero. |
| `math.sign($number)` | Returns the value 1 if the number provided is positive, -1 if it is negative, or 0 if the number is 0. |
| `math.sin($number)` | Returns the sine of the provided number in radians. |
| `math.sinh($number)` | Returns the hyperbolic sine of the provided number in radians. |
| `math.sqrt($number)` | Returns the square root of the provided number |
| `math.tan($number)` | Returns the tangent of the provided number in radians. |
| `math.tanh($number)` | Returns the hyperbolic tangent of the provided number in radians. |
| `math.trunc($number)` | Returns the integer portion of the provided number by removing any fractional portion. |
