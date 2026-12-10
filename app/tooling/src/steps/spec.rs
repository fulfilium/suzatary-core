//! What a step reads of the tree, as one set of paths.

use crate::Error;

/// A set of the tree's paths, each entry covering what is under it. `AllBut` holds every path
/// under no skip, and those under a `but` though a skip holds them. `Only` holds its paths, the
/// flake and, unless one of them is a script, all of `scripts/`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Spec {
    All,
    AllBut {
        skips: Vec<String>,
        but: Vec<String>,
    },
    Only(Vec<String>),
}

/// Whether `path` is `dir` or under it.
pub(crate) fn under(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

impl Spec {
    #[must_use]
    pub fn reads(&self, path: &str) -> bool {
        let any = |paths: &[String]| paths.iter().any(|p| under(path, p));
        match self {
            Spec::All => true,
            Spec::AllBut { skips, but } => !any(skips) || any(but),
            Spec::Only(paths) => {
                any(paths)
                    || ["flake.nix", "flake.lock"].iter().any(|p| under(path, p))
                    || (!paths.iter().any(|p| p.starts_with("scripts/")) && under(path, "scripts"))
            }
        }
    }

    /// The paths an `AllBut` skips; none for another.
    #[must_use]
    pub fn skips(&self) -> &[String] {
        match self {
            Spec::AllBut { skips, .. } => skips,
            Spec::All | Spec::Only(_) => &[],
        }
    }

    /// The spec reading, of `scripts/`, only `scripts` (paths under it).
    pub(crate) fn running(self, scripts: Vec<String>) -> Spec {
        match self {
            Spec::All => Spec::AllBut {
                skips: vec!["scripts".into()],
                but: scripts,
            },
            Spec::AllBut { mut skips, mut but } => {
                skips.push("scripts".into());
                but.extend(scripts);
                Spec::AllBut { skips, but }
            }
            Spec::Only(mut paths) => {
                paths.extend(scripts);
                Spec::Only(paths)
            }
        }
    }

    /// The spec reading `paths` too.
    pub(crate) fn reading(self, paths: &[&str]) -> Spec {
        let unread: Vec<String> = paths
            .iter()
            .filter(|p| !self.reads(p))
            .map(|p| (*p).to_owned())
            .collect();
        match self {
            Spec::All => Spec::All,
            Spec::AllBut { skips, mut but } => {
                but.extend(unread);
                Spec::AllBut { skips, but }
            }
            Spec::Only(mut paths) => {
                paths.extend(unread);
                Spec::Only(paths)
            }
        }
    }

    /// The spec's words: `all`, `all-but:<path>…` with each `but` as `!<path>`, or
    /// `only:<path>…`, the paths joined by `sep`.
    pub(crate) fn words(&self, sep: &str) -> String {
        match self {
            Spec::All => "all".into(),
            Spec::AllBut { skips, but } => {
                let but = but.iter().map(|p| format!("!{p}"));
                let all: Vec<String> = skips.iter().cloned().chain(but).collect();
                format!("all-but:{}", all.join(sep))
            }
            Spec::Only(paths) => format!("only:{}", paths.join(sep)),
        }
    }

    /// Every path but those `words` name: `<path>` skipped, `!<path>` read though a skip holds it.
    pub(crate) fn all_but(words: Vec<String>) -> Spec {
        let (but, skips): (Vec<String>, Vec<String>) =
            words.into_iter().partition(|p| p.starts_with('!'));
        let but = but.into_iter().map(|p| p[1..].to_owned()).collect();
        Spec::AllBut { skips, but }
    }

    /// The words of [`Spec::words`], the paths parted by commas or spaces.
    pub(crate) fn parse(text: &str) -> Result<Spec, Error> {
        let paths = |rest: &str| -> Vec<String> {
            rest.split([',', ' '])
                .filter(|p| !p.is_empty())
                .map(str::to_owned)
                .collect()
        };
        if text == "all" {
            Ok(Spec::All)
        } else if let Some(rest) = text.strip_prefix("all-but:") {
            let (but, skips): (Vec<String>, Vec<String>) =
                paths(rest).into_iter().partition(|p| p.starts_with('!'));
            let but = but.into_iter().map(|p| p[1..].to_owned()).collect();
            Ok(Spec::AllBut { skips, but })
        } else if let Some(rest) = text.strip_prefix("only:") {
            Ok(Spec::Only(paths(rest)))
        } else {
            Err(Error::Usage(format!(
                "a spec is all, all-but:<paths> or only:<paths>, not {text}"
            )))
        }
    }
}
