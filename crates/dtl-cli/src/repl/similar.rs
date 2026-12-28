//! Finding what a mistyped name may have been meant to be.

use super::Session;

/// Helpers whose names are like one that does not exist.
pub fn similar(session: &Session, wanted: &str) -> Vec<String> {
    let names = session.engine.helper_names().into_iter();
    let is_close = |name: &&str| {
        let short = name.len().min(wanted.len());
        short > 1
            && (distance(name, wanted) <= 1 + short / 4
                || short > 2 && (name.starts_with(wanted) || wanted.starts_with(*name)))
    };
    names.filter(is_close).take(5).map(|name| format!("{name}()")).collect()
}

/// How many letters have to be added, removed or changed.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, from) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, to) in b.iter().enumerate() {
            let changed = diagonal + usize::from(from != *to);
            diagonal = row[j + 1];
            row[j + 1] = changed.min(row[j] + 1).min(diagonal + 1);
        }
    }
    row[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_names_that_are_nearly_right() {
        let session = Session::default();
        assert!(similar(&session, "lenght").contains(&"length()".to_string()));
        assert!(similar(&session, "flaten").contains(&"flatten()".to_string()));
        assert!(similar(&session, "xyzzy").is_empty());
    }
}
