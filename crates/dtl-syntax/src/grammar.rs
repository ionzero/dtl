//! The DTL grammar, as a parsing expression grammar (PEG).
//!
//! Each operator level is one rule, from loosest (`or`) to tightest (`power`).
//! Every alternative can be ruled out from its first few characters, so the
//! parser does not re-read nested text and needs no cache.

use crate::ast::{Expr, Key, Number, Op, Step};
use std::cell::Cell;

peg::parser! {
    pub grammar dtl(nesting: &Nesting) for str {
        pub rule expression() -> Expr
            = _ e:or()? _ { e.unwrap_or(Expr::Undefined) }

        // ---- Operators, loosest first ----

        rule or() -> Expr = chain(<and()>, <"||" { Op::Or }>)
        rule and() -> Expr = chain(<comparison()>, <"&&" { Op::And }>)
        rule comparison() -> Expr = chain(<flow()>, <comparison_op()>)

        /// Ranges and `->` share a level.
        rule flow() -> Expr
            = first:append() range:range_tail()? targets:(_ "->" _ t:target() { t })*<0,100>
            {
                let start = match range {
                    Some((end, step)) => Expr::Range {
                        start: Box::new(first), end: Box::new(end), step: step.map(Box::new),
                    },
                    None => first,
                };
                targets.into_iter().fold(start, send_to)
            }

        rule range_tail() -> (Expr, Option<Expr>)
            = _ ".." _ end:append() step:(":" s:append() { s })? { (end, step) }

        rule target() -> Expr = append() / name:name() { Expr::text(name) }

        rule append() -> Expr = chain(<additive()>, <append_op()>)
        rule additive() -> Expr = chain(<multiplicative()>, <additive_op()>)

        // Division handles its own leading space; see `divide`.
        rule multiplicative() -> Expr
            = first:power() rest:(op:multiplicative_op() _ value:power() { Step { op, value } })*
            { Expr::chain(first, rest) }

        // `^(` starts a call to the `^` helper.
        rule power() -> Expr
            = base:primary() exponent:(_ "^" !"(" _ e:nested(<power()>) { e })?
            {
                match exponent {
                    Some(e) => Expr::Power { base: Box::new(base), exponent: Box::new(e) },
                    None => base,
                }
            }

        rule chain(operand: rule<Expr>, operator: rule<Op>) -> Expr
            = first:operand() rest:(_ op:operator() _ value:operand() { Step { op, value } })*
            { Expr::chain(first, rest) }

        rule comparison_op() -> Op
            = "<=>" { Op::Compare }
            / "=~" { Op::Matches }
            / "=" "="+ { Op::Equal }
            / "!" "="+ { Op::NotEqual }
            / "<" "="+ { Op::LessOrEqual }
            / ">" "="+ { Op::GreaterOrEqual }
            / "<" { Op::Less }
            / ">" { Op::Greater }

        // `&(` starts a call to the `&` helper.
        rule append_op() -> Op = "&" !['&' | '('] { Op::Append }
        rule additive_op() -> Op = "+" { Op::Add } / "-" !">" { Op::Subtract }
        rule multiplicative_op() -> Op
            = _ "*" { Op::Multiply } / _ "%" { Op::Remainder } / divide() { Op::Divide }

        /// In a list, `$a /x/` is two items: a value and a regex. So a slash
        /// is division unless it has space before it and reads as a regex.
        rule divide() = "/" !['/' | '*'] / _ !regex() "/"

        // ---- Values ----

        rule primary() -> Expr = nested(<value()>)

        rule value() -> Expr
            = quoted_text()
            / value:number_literal() { Expr::Number { value } }
            / word(<"true">) { Expr::Boolean { value: true } }
            / word(<"false">) { Expr::Boolean { value: false } }
            / (word(<"undefined">) / word(<"undef">)) { Expr::Undefined }
            / regex()
            / "@" path:key()+ { Expr::Variable { internal: true, path } }
            / variable()
            / target:(group() / call()) path:following_path() {
                if path.is_empty() { target } else { Expr::Access { target: Box::new(target), path } }
            }
            / "!" _ value:primary() { Expr::Not { value: Box::new(value) } }
            / "[" _ items:(e:or() separator() { e })* "]" { Expr::Array { items } }
            / "{" _ entries:(e:primary() separator() { e })* "}" { Expr::Object { entries } }
            / embedded_variable()

        rule group() -> Expr
            = "(" items:(_ e:or() _ ":"? { e })+ _ ")" { parenthesized(items) }

        rule call() -> Expr
            = name:$(helper_char()+) "(" _ args:(e:or() separator() { e })* ")"
            { Expr::Call { name: name.to_string(), args } }

        /// Bare text around a variable: `item-$id` is `"item-" & $id`. It cannot
        /// start with a sign, because `-$a` would look like arithmetic.
        rule embedded_variable() -> Expr
            = !['-' | '+'] before:bare_text() variable:variable() after:bare_text()?
            {
                let mut rest = vec![Step { op: Op::Append, value: variable }];
                rest.extend(after.map(|value| Step { op: Op::Append, value }));
                Expr::chain(before, rest)
            }

        // ---- Variables and paths ----

        rule variable() -> Expr
            = path:variable_path() { Expr::Variable { internal: false, path } }

        rule variable_path() -> Vec<Key>
            = "$" "."? "{" path:key()+ "}" { path }
            / "$" "."? path:key()+ { path }
            / "$." { Vec::new() }

        rule following_path() -> Vec<Key>
            = &['.' | '['] path:key()+ { path } / { Vec::new() }

        rule key() -> Key
            = "[" _ e:or() _ "]" { key_from(e) }
            / "[" name:name() "]" { Key::Name(name.into()) }
            / "." name:name() { Key::Name(name.into()) }
            / "*" { Key::Name("*".into()) }
            / name:name() { Key::Name(name.into()) }

        // ---- Text, numbers and regexes ----

        rule quoted_text() -> Expr
            = text:(quoted('\'') / quoted('"') / quoted('`')) { Expr::text(text) }

        rule quoted(mark: char) -> String
            = [c if c == mark] text:quoted_char(mark)* [c if c == mark] { text.into_iter().collect() }

        /// A backslash keeps the next character as it is, whatever it is.
        rule quoted_char(mark: char) -> char = "\\" c:[_] { c } / [c if c != mark]

        rule number_literal() -> Number
            = negative:sign() "0x" d:$(['0'..='9' | 'a'..='f' | 'A'..='F']+) { number(negative, 16, d) }
            / negative:sign() "0o" d:$(['0'..='7']+) { number(negative, 8, d) }
            / negative:sign() "0b" d:$(['0' | '1']+) { number(negative, 2, d) }
            / negative:sign() d:$((digit()* "." digit()+ / digit()+) exponent()?) { number(negative, 10, d) }

        rule sign() -> bool = "-" { true } / "+"? { false }
        rule digit() = ['0'..='9']
        rule exponent() = ['e' | 'E'] ['+' | '-']? digit()+

        rule regex() -> Expr
            = "m"? "/" !['/' | '*'] pattern:regex_part()+ "/" flags:$(['g' | 'i' | 'm' | 's' | 'u' | 'y']*)
            { Expr::Regex { pattern: pattern.concat(), flags: flags.to_string() } }

        rule regex_part() -> &'input str
            = "\\" c:$(['/' | ' ']) { c } / $([^ '/' | ' '])

        // ---- Characters and spacing ----

        rule word(text: rule<()>) = text() !['a'..='z' | 'A'..='Z' | '0'..='9' | '_']

        rule name() -> String = n:$(name_char()+) { n.to_string() }

        rule name_char() = [^ '\'' | '"' | ',' | '.' | '+' | '=' | '>' | '<' | '(' | ')' | '\\'
            | '[' | ']' | '\0'..='\x1F' | '\x7f' | '/' | ':' | '}' | '{' | ' ']

        rule bare_text() -> Expr
            = text:("\\" c:[_] { c } / bare_char())+ { Expr::text(String::from_iter(text)) }

        rule bare_char() -> char = c:[^ '\'' | '"' | '(' | ')' | '[' | ']' | '\\' | '{' | '}'
            | '\0'..='\x1F' | '\x7f' | '/' | ' ' | '$'] { c }

        rule helper_char() = ['a'..='z' | 'A'..='Z' | '0'..='9' | '_' | '#' | '&' | '^' | '?'
            | '.' | '@' | '\\' | '\u{2200}'..='\u{22ff}']

        rule separator() = quiet!{ (blank() / ",")* }
        rule _ = quiet!{ blank()* }
        rule blank() = [' ' | '\t' | '\r' | '\n']
            / "//" [^ '\n']*
            / "/*" (!"*/" [_])* "*/"

        /// Runs a rule one level deeper, and fails if that is too deep.
        rule nested<T>(inner: rule<T>) -> T
            = ({? nesting.enter() }) found:inner() ({ nesting.leave() }) { found }
            / ({ nesting.leave() }) never() { unreachable!() }

        rule never() = [_] {? Err("value") }
    }
}

// ---- Building the tree ----

fn number(negative: bool, radix: u32, digits: &str) -> Number {
    Number { negative, radix, digits: digits.to_string() }
}

fn key_from(expr: Expr) -> Key {
    match expr {
        Expr::Text { value } => Key::Name(value),
        other => Key::Computed(other),
    }
}

/// `input -> a -> b` is `transform(transform(input a) b)`.
fn send_to(input: Expr, target: Expr) -> Expr {
    Expr::Call { name: "transform".to_string(), args: vec![input, target] }
}

/// `(a)` is grouping, `(a b)` is a pair, and anything longer is a list.
fn parenthesized(mut items: Vec<Expr>) -> Expr {
    match items.len() {
        1 => items.remove(0),
        2 => {
            let value = Box::new(items.remove(1));
            Expr::Pair { key: Box::new(items.remove(0)), value }
        }
        _ => Expr::Array { items },
    }
}

// ---- Limiting how deep brackets go ----

/// Counts how deeply the parser is nested, and stops it at a limit.
pub struct Nesting {
    depth: Cell<usize>,
    limit: usize,
    exceeded: Cell<bool>,
}

impl Nesting {
    pub fn new(limit: usize) -> Self {
        Nesting { depth: Cell::new(0), limit, exceeded: Cell::new(false) }
    }

    pub fn exceeded(&self) -> bool {
        self.exceeded.get()
    }

    /// Once the limit is hit the whole parse fails, so the count no longer
    /// matters and both methods leave it alone.
    pub fn enter(&self) -> Result<(), &'static str> {
        if self.exceeded.get() || self.depth.get() >= self.limit {
            self.exceeded.set(true);
            return Err("less nesting");
        }
        self.depth.set(self.depth.get() + 1);
        Ok(())
    }

    pub fn leave(&self) {
        if !self.exceeded.get() {
            self.depth.set(self.depth.get() - 1);
        }
    }
}
