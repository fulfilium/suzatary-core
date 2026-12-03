//! Where a deployment gets a bundle: `release:<bundle>`, `plugins:<commit>` or `data:<path>`.

use std::fmt;
use std::path::PathBuf;

use super::BundlePath;
use suzatary_health::health::plugin::{ManifestError, PluginName};

/// The flake the public plugins repository's bundles are built by.
pub const PLUGINS_FLAKE: &str = "github:fulfilium/suzatary-plugins";

/// Where a bundle comes from, which decides the directory the box reads it in. Its bytes are
/// trusted only by the digests the instance pins beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whence {
    /// A bundle this repository's release builds (`.#suzatary-plugins`), by its directory there.
    Release(PluginName),
    /// The public plugins repository's flake output at this commit, fetched from the binary cache.
    Plugins(Commit),
    /// Committed bytes under the data repository, at this directory.
    Data(BundlePath),
}

/// A full git commit id: 40 lower-case hex digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit(String);

/// The directories a bundle is read in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    /// The release's bundles, one directory each.
    pub release: PathBuf,
    /// The prefix of each fetched bundle's link: `<prefix>plugin-<name>`.
    pub fetched: PathBuf,
    /// The data repository.
    pub data: PathBuf,
}

impl Whence {
    /// Parse `release:<bundle>`, `plugins:<commit>` or `data:<path>`.
    ///
    /// # Errors
    /// [`ManifestError::BadFrom`], naming the text.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let bad = || ManifestError::BadFrom(text.to_owned());
        match text.split_once(':').ok_or_else(bad)? {
            ("release", bundle) => PluginName::parse(bundle)
                .map(Whence::Release)
                .map_err(|_| bad()),
            ("plugins", commit)
                if commit.len() == 40
                    && commit
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) =>
            {
                Ok(Whence::Plugins(Commit(commit.to_owned())))
            }
            ("data", path) => BundlePath::directory(path)
                .map(Whence::Data)
                .ok_or_else(bad),
            _ => Err(bad()),
        }
    }

    /// The directory plugin `name`'s bundle is read in.
    #[must_use]
    pub fn dir(&self, roots: &Roots, name: &PluginName) -> PathBuf {
        match self {
            Whence::Release(bundle) => roots.release.join(bundle.as_str()),
            Whence::Plugins(_) => {
                let mut link = roots.fetched.clone().into_os_string();
                link.push(format!("plugin-{name}"));
                PathBuf::from(link)
            }
            Whence::Data(path) => roots.data.join(path.as_str()),
        }
    }

    /// The flake output a deploy fetches for plugin `name`, or `None` for a bundle it does not
    /// fetch: the release's comes with the app, and the data repository's with the data.
    #[must_use]
    pub fn fetched(&self, name: &PluginName) -> Option<String> {
        match self {
            Whence::Plugins(Commit(commit)) => Some(format!("{PLUGINS_FLAKE}/{commit}#{name}")),
            Whence::Release(_) | Whence::Data(_) => None,
        }
    }
}

impl fmt::Display for Whence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Whence::Release(bundle) => write!(f, "release:{bundle}"),
            Whence::Plugins(Commit(commit)) => write!(f, "plugins:{commit}"),
            Whence::Data(path) => write!(f, "data:{path}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whence_prints_as_it_parses_and_resolves_under_its_root() {
        let roots = Roots {
            release: PathBuf::from("/r"),
            fetched: PathBuf::from("/roots/deploy-"),
            data: PathBuf::from("/d"),
        };
        let ics = PluginName::parse("ics").expect("a name");
        let commit = "c0de".repeat(10);
        for (text, dir, fetched) in [
            ("release:ics", "/r/ics", None),
            ("data:plugins/ics", "/d/plugins/ics", None),
            (
                &*format!("plugins:{commit}"),
                "/roots/deploy-plugin-ics",
                Some(format!("{PLUGINS_FLAKE}/{commit}#ics")),
            ),
        ] {
            let whence = Whence::parse(text).expect(text);
            assert_eq!(whence.to_string(), text);
            assert_eq!(whence.dir(&roots, &ics), PathBuf::from(dir));
            assert_eq!(whence.fetched(&ics), fetched);
        }
        for bad in [
            "ics",
            "release:../ics",
            "data:../plugins",
            "data:/etc",
            "plugins:c0de",
            "git:x",
        ] {
            assert_eq!(
                Whence::parse(bad),
                Err(ManifestError::BadFrom(bad.to_owned())),
                "{bad}"
            );
        }
    }
}
