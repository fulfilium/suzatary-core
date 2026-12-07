//! What the pull requests of a release say it does to the roadmap: their `Completes:` and
//! `Advances:` lines.

use crate::Error;

/// A todo's id: lower-case letters, digits, `_` and `-`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct TodoId(String);

impl TodoId {
    pub(crate) fn parse(word: &str) -> Option<TodoId> {
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-".contains(c);
        (!word.is_empty() && word.chars().all(plain)).then(|| TodoId(word.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Completes,
    Advances,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::Completes => "Completes",
            Kind::Advances => "Advances",
        }
    }
}

/// One todo named by one pull request.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Claim {
    pub(crate) pr: u32,
    pub(crate) kind: Kind,
    pub(crate) todo: TodoId,
}

impl Claim {
    /// The note an upkeep completion carries: the pull request, and the release.
    pub(crate) fn note(&self, version: &str) -> String {
        format!("{}=PR #{}, {version}", self.todo.as_str(), self.pr)
    }
}

/// The claims of pull request `pr`'s description, in order. A word after `Completes:` or
/// `Advances:` that is no todo id is an error: a release that skipped it would drop a completion.
pub(crate) fn claims(pr: u32, body: &str) -> Result<Vec<Claim>, Error> {
    let mut found = Vec::new();
    for line in body.lines() {
        let line = line.trim_start();
        for kind in [Kind::Completes, Kind::Advances] {
            let Some(rest) = line
                .strip_prefix(kind.word())
                .and_then(|rest| rest.strip_prefix(':'))
            else {
                continue;
            };
            for word in rest.split([' ', '\t', ',']).filter(|word| !word.is_empty()) {
                let todo = TodoId::parse(word).ok_or_else(|| {
                    Error::Said(format!(
                        "#{pr}'s {}: line names \"{word}\", which is not a todo id: mend its \
                         description, then release again. Nothing is released.",
                        kind.word()
                    ))
                })?;
                found.push(Claim { pr, kind, todo });
            }
        }
    }
    Ok(found)
}

/// The todos of `kind` the claims name, each once, in the order first named.
pub(crate) fn ids(claims: &[Claim], kind: Kind) -> Vec<&TodoId> {
    let mut seen = Vec::new();
    for claim in claims.iter().filter(|claim| claim.kind == kind) {
        if !seen.contains(&&claim.todo) {
            seen.push(&claim.todo);
        }
    }
    seen
}

/// The ids `suzatary release known` found on the roadmap, of its lines `<where> <id>`.
pub(crate) fn on_roadmap(known: &str) -> Vec<TodoId> {
    known
        .lines()
        .filter_map(|line| line.strip_prefix("roadmap "))
        .filter_map(TodoId::parse)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn todo(word: &str) -> TodoId {
        TodoId::parse(word).expect("a todo id")
    }

    #[test]
    fn a_description_names_what_it_completes_and_advances() {
        let body =
            "Text.\r\nCompletes: alpha, beta\tgamma\n  Advances: delta\nNot Completes: zeta\n";
        let found = claims(7, body).expect("every word is an id");
        let named: Vec<(Kind, &str)> = found.iter().map(|c| (c.kind, c.todo.as_str())).collect();
        assert_eq!(
            named,
            [
                (Kind::Completes, "alpha"),
                (Kind::Completes, "beta"),
                (Kind::Completes, "gamma"),
                (Kind::Advances, "delta"),
            ]
        );
    }

    #[test]
    fn a_word_that_is_no_id_stops_the_release() {
        let refused = claims(9, "Completes: alpha, Not An Id").expect_err("a refusal");
        assert!(
            refused
                .to_string()
                .contains("#9's Completes: line names \"Not\"")
        );
    }

    #[test]
    fn a_todo_named_twice_is_listed_once_in_the_order_first_named() {
        let mut found = claims(1, "Completes: b a").expect("ids");
        found.extend(claims(2, "Completes: a c\nAdvances: b").expect("ids"));
        let completes: Vec<&str> = ids(&found, Kind::Completes)
            .iter()
            .map(|t| t.as_str())
            .collect();
        assert_eq!(completes, ["b", "a", "c"]);
        assert_eq!(ids(&found, Kind::Advances), [&todo("b")]);
    }
}
