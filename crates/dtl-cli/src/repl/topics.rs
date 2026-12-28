//! The topics of the help, and the groups that helpers are listed in.

pub struct Topic {
    pub name: &'static str,
    /// Other words that lead here, such as the operators.
    pub words: &'static str,
    pub summary: &'static str,
    /// A line that starts with `> ` is an example. One that starts with `data: `
    /// is the input for the examples after it.
    pub text: &'static str,
}

macro_rules! topic {
    ($name:literal, $words:literal, $summary:literal) => {
        Topic {
            name: $name,
            words: $words,
            summary: $summary,
            text: include_str!(concat!("topics/", $name, ".txt")),
        }
    };
}

pub const TOPICS: [Topic; 9] = [
    topic!("basics", "expressions start intro tutorial", "What an expression is"),
    topic!("paths", "$ $. variables dot brackets data", "Reaching into the data"),
    topic!(
        "operators",
        "+ - * / % ^ & == != < > <= >= <=> && || ! =~ -> .. precedence",
        "Arithmetic, joining, comparing and ranges"
    ),
    topic!(
        "missing",
        "undefined null empty true false truth default",
        "Missing data, and what counts as true"
    ),
    topic!(
        "types",
        "numbers num text string strings conversion coercion boolean",
        "Numbers, text, and turning one into the other"
    ),
    topic!("building", "list lists array arrays object objects { [", "Making lists and objects"),
    topic!(
        "transforms",
        "(: :) $item $index @index @all $extra $memo templates library",
        "Running expressions on every item, and named transforms"
    ),
    topic!("regexes", "regexp pattern patterns =~", "Matching and replacing with patterns"),
    topic!("dates", "time timezone timezones zone @timezone", "Dates, times and time zones"),
];

/// Every helper, by what it is for.
pub const GROUPS: [(&str, &str); 9] = [
    ("Choosing", "? fne derive exists empty typeof"),
    ("Every item", "map grep first reduce group sort sort_by"),
    ("Lists", "length head tail slice extract reverse join segment member union intersection difference subset"),
    ("Objects", "keys values pairs flatten unflatten inject"),
    ("Text", "& lc uc capitalize substr explode split replace match regex escape sprintf template"),
    ("Numbers", "num tofixed rand random bignumber_clean"),
    ("Dates", "now strftime tz_offset"),
    ("Data and codes", "to_json from_json to_base64 from_base64 to_hex to_bytes from_bytes url_encode url_decode bit_group remap hash scrypt uuid random_bytes random_string"),
    ("Running", "transform chain repeat debug"),
];
