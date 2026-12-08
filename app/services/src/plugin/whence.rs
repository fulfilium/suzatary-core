//! Where a deployment gets a bundle, and which bundle it is.

use std::fmt;
use std::path::PathBuf;

use super::BundlePath;
use suzatary_health::health::plugin::{ManifestError, PluginName};

/// The flake the public plugins repository's bundles are built by.
const PLUGINS_FLAKE: &str = "github:fulfilium/suzatary-plugins";

/// Where a bundle comes from, which decides the directory the box reads it in. Its bytes are
/// trusted only by the digests the instance pins beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whence {
    /// A bundle this repository's release builds (`.#suzatary-plugins`), by its directory there.
    Release(PluginName),
    /// The plugins repository's flake output of this name at this commit.
    Plugins(Commit, PluginName),
    /// Committed bytes in the data repository, at this directory, named by its last segment.
    Data(BundlePath, PluginName),
}

/// A full git commit id: 40 lower-case hex digits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit(String);

/// The directories a bundle is read in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    /// The release's bundles, one directory each.
    pub release: PathBuf,
    /// The prefix of each fetched bundle's link: `<prefix>plugin-<table>`.
    pub fetched: PathBuf,
    /// The data repository.
    pub data: PathBuf,
}

impl Whence {
    /// Parse `release:<bundle>`, `plugins:<commit>#<bundle>` or `data:<path>/<bundle>`.
    ///
    /// # Errors
    /// [`ManifestError::BadFrom`], naming the text.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let bad = || ManifestError::BadFrom(text.to_owned());
        let bundle = |name: &str| PluginName::parse(name).map_err(|_| bad());
        match text.split_once(':').ok_or_else(bad)? {
            ("release", name) => bundle(name).map(Whence::Release),
            ("plugins", output) => {
                let (commit, name) = output.split_once('#').ok_or_else(bad)?;
                let hex = commit.len() == 40
                    && (commit.bytes()).all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
                if !hex {
                    return Err(bad());
                }
                Ok(Whence::Plugins(Commit(commit.to_owned()), bundle(name)?))
            }
            ("data", path) => {
                let path = BundlePath::directory(path).ok_or_else(bad)?;
                let name = bundle(path.as_str().rsplit('/').next().unwrap_or_default())?;
                Ok(Whence::Data(path, name))
            }
            _ => Err(bad()),
        }
    }

    #[must_use]
    pub fn bundle(&self) -> &PluginName {
        match self {
            Whence::Release(bundle) | Whence::Plugins(_, bundle) | Whence::Data(_, bundle) => {
                bundle
            }
        }
    }

    /// The directory the table `table`'s bundle is read in.
    #[must_use]
    pub fn dir(&self, roots: &Roots, table: &PluginName) -> PathBuf {
        match self {
            Whence::Release(bundle) => roots.release.join(bundle.as_str()),
            Whence::Plugins(_, bundle) => {
                let mut link = roots.fetched.clone().into_os_string();
                link.push(format!("plugin-{table}"));
                PathBuf::from(link).join(bundle.as_str())
            }
            Whence::Data(path, _) => roots.data.join(path.as_str()),
        }
    }

    /// The flake output a deploy fetches, or `None` for a bundle it does not fetch: the
    /// release's comes with the app, and the data repository's with the data.
    #[must_use]
    pub fn fetched(&self) -> Option<String> {
        match self {
            Whence::Plugins(Commit(commit), bundle) => {
                Some(format!("{PLUGINS_FLAKE}/{commit}#{bundle}"))
            }
            Whence::Release(_) | Whence::Data(..) => None,
        }
    }
}

impl fmt::Display for Whence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Whence::Release(bundle) => write!(f, "release:{bundle}"),
            Whence::Plugins(Commit(commit), bundle) => write!(f, "plugins:{commit}#{bundle}"),
            Whence::Data(path, _) => write!(f, "data:{path}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stored format: each spelling prints as it parses, names its bundle, and resolves under
    /// its root; a fetched bundle links by its table's name, so two tables of one bundle do not
    /// share a link.
    #[test]
    fn a_whence_prints_as_it_parses_and_names_its_bundle() {
        let roots = Roots {
            release: PathBuf::from("/r"),
            fetched: PathBuf::from("/roots/deploy-"),
            data: PathBuf::from("/d"),
        };
        let table = PluginName::parse("ics2").expect("a name");
        let commit = "c0de".repeat(10);
        for (text, dir, fetched) in [
            ("release:ics", "/r/ics", None),
            ("data:plugins/ics", "/d/plugins/ics", None),
            (
                &*format!("plugins:{commit}#ics"),
                "/roots/deploy-plugin-ics2/ics",
                Some(format!("{PLUGINS_FLAKE}/{commit}#ics")),
            ),
        ] {
            let whence = Whence::parse(text).expect(text);
            assert_eq!(whence.to_string(), text);
            assert_eq!(whence.bundle().as_str(), "ics", "{text}");
            assert_eq!(whence.dir(&roots, &table), PathBuf::from(dir));
            assert_eq!(whence.fetched(), fetched);
        }
        for bad in [
            "ics",
            "release:../ics",
            "data:../plugins",
            "data:/etc",
            "data:plugins/ics-feed",
            "plugins:c0de#ics",
            &*format!("plugins:{commit}"),
            &*format!("plugins:{commit}#../ics"),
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
