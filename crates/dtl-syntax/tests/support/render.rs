//! Writes a tree as text in two ways, so that trees can be compared.

use dtl_syntax::ast::{Expr, Key, Number};

/// `Grouped` shows how operators nest. `Flat` shows only their order, so two
/// trees with equal `Flat` text differ at most in precedence.
#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Grouped,
    Flat,
}

impl Style {
    pub fn group(self, text: String) -> String {
        match self {
            Style::Grouped => format!("({text})"),
            Style::Flat => text,
        }
    }
}

pub fn render(expr: &Expr, style: Style) -> String {
    let show = |expr: &Expr| render(expr, style);
    match expr {
        Expr::Undefined => "undefined".into(),
        Expr::Boolean { value } => value.to_string(),
        Expr::Number { value } => show_number(to_f64(value)),
        Expr::Text { value } => format!("{value:?}"),
        Expr::Regex { pattern, flags } => format!("/{pattern:?}/{flags}"),
        Expr::Variable { internal, path } => {
            format!("{}{}", if *internal { "@" } else { "$" }, show_path(path, style))
        }
        Expr::Access { target, path } => format!("<{}>{}", show(target), show_path(path, style)),
        Expr::Chain { first, rest } => rest.iter().fold(show(first), |left, step| {
            let op = serde_json::to_value(step.op).unwrap();
            style.group(format!("{left} {} {}", op.as_str().unwrap(), show(&step.value)))
        }),
        Expr::Power { base, exponent } => {
            style.group(format!("{} ^ {}", show(base), show(exponent)))
        }
        Expr::Not { value } => style.group(format!("! {}", show(value))),
        Expr::Range { start, end, step } => {
            let step = step.as_ref().map_or(String::new(), |step| format!(" : {}", show(step)));
            style.group(format!("{} .. {}{step}", show(start), show(end)))
        }
        Expr::Pair { key, value } => format!("pair<{} {}>", show(key), show(value)),
        Expr::Array { items } => format!("[{}]", show_all(items, style)),
        Expr::Object { entries } => format!("{{{}}}", show_all(entries, style)),
        Expr::Call { name, args } => format!("{name}<{}>", show_all(args, style)),
    }
}

fn show_all(items: &[Expr], style: Style) -> String {
    items.iter().map(|item| render(item, style)).collect::<Vec<_>>().join(" ")
}

fn show_path(path: &[Key], style: Style) -> String {
    path.iter()
        .map(|key| match key {
            Key::Name(name) => format!(".{name:?}"),
            Key::Computed(expr) => format!(".[{}]", render(expr, style)),
        })
        .collect()
}

pub fn show_number(value: f64) -> String {
    format!("{:?}", value + 0.0)
}

/// Close enough for comparison with 6.0, which also used doubles here.
fn to_f64(number: &Number) -> f64 {
    let size = match number.radix {
        10 => number.digits.parse().unwrap(),
        radix => number.digits.chars().fold(0.0, |total, digit| {
            total * f64::from(radix) + f64::from(digit.to_digit(radix).unwrap())
        }),
    };
    if number.negative {
        -size
    } else {
        size
    }
}
