//! What an expression uses of the values that helpers such as `map()` give for each item.

use crate::ast::{Expr, Key};

/// The helpers that run a transform on each item, and which of their arguments, counting
/// from 0, are transforms.
pub const ITEM_HELPERS: [(&str, &[usize]); 5] =
    [("map", &[1]), ("grep", &[1, 2]), ("first", &[1]), ("group", &[1, 2]), ("reduce", &[1])];

/// Knowing this before a list is processed saves making values that nobody looks at.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Uses {
    /// `@index`
    pub index: bool,
    /// `@all`
    pub all: bool,
    /// `$index`, the old name of `@index`.
    pub old_index: bool,
    /// `$all`, the old name of `@all`.
    pub old_all: bool,
    /// All of `$`, or a part of it that is not known before the expression runs. The old
    /// names are in there.
    pub whole_input: bool,
}

impl Uses {
    pub fn of(expr: &Expr) -> Self {
        let mut uses = Uses::default();
        uses.look_at(expr);
        uses
    }

    pub fn and(self, other: Uses) -> Self {
        Uses {
            index: self.index || other.index,
            all: self.all || other.all,
            old_index: self.old_index || other.old_index,
            old_all: self.old_all || other.old_all,
            whole_input: self.whole_input || other.whole_input,
        }
    }

    /// What to tell someone who uses the old names.
    pub fn advice(&self) -> Option<&'static str> {
        match (self.old_index, self.old_all) {
            (true, true) => Some("$index and $all are deprecated, use @index and @all"),
            (true, false) => Some("$index is deprecated, use @index"),
            (false, true) => Some("$all is deprecated, use @all"),
            (false, false) => None,
        }
    }

    fn look_at(&mut self, expr: &Expr) {
        match expr {
            Expr::Variable { internal, path } => {
                let name = match path.first() {
                    Some(Key::Name(name)) => Some(&**name),
                    _ => None,
                };
                match (internal, name) {
                    (true, Some("index")) => self.index = true,
                    (true, Some("all")) => self.all = true,
                    (true, Some(_)) => {}
                    (true, None) => (self.index, self.all) = (true, true),
                    (false, Some("index")) => self.old_index = true,
                    (false, Some("all")) => self.old_all = true,
                    (false, Some(_)) => {}
                    (false, None) => self.whole_input = true,
                }
            }
            // With only a transform, `transform()` gives it all of the input.
            Expr::Call { name, args } if name == "transform" && args.len() == 1 => {
                self.whole_input = true;
            }
            _ => {}
        }
        expr.for_each_child(&mut |child| self.look_at(child));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uses(source: &str) -> Uses {
        Uses::of(&crate::parse(source).unwrap())
    }

    #[test]
    fn finds_names_wherever_they_are() {
        let index = Uses { index: true, ..Uses::default() };
        let old_index = Uses { old_index: true, ..Uses::default() };
        let whole_input = Uses { whole_input: true, ..Uses::default() };
        for (source, expected) in [
            ("$item.index & $indexes & $item.all", Uses::default()),
            ("[1 {('a' uc(@index))}]", index),
            ("$item[$index]", old_index),
            ("?($a $b !($index % 2))", old_index),
            ("$['index']", old_index),
            ("$[$name]", whole_input),
            ("$. -> 'other'", whole_input),
            ("transform('other')", whole_input),
            ("transform($item 'other')", Uses::default()),
            // This belongs to the inner list.
            ("map($item '(: $index & @all :)')", Uses::default()),
            ("@all.0", Uses { all: true, ..Uses::default() }),
            ("@[$name]", Uses { index: true, all: true, ..Uses::default() }),
        ] {
            assert_eq!(uses(source), expected, "{source}");
        }
    }
}
