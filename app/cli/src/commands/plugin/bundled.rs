//! A bundle's files, read from its directory, and the pins they are held to.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use suzatary_health::health::plugin::PluginName;
use suzatary_services::plugin::{
    Bundle, Digest, Manifest, Pin, Release, Roots, Shape, Shipped, Whence,
};

/// The bundle's own manifest, at its directory's root.
pub const MANIFEST: &str = "plugin.toml";

/// A bundle as its directory holds it: `plugin.toml` and the files it names, each read once,
/// so the bytes the host loads are the bytes the digests are of.
pub struct Files {
    pub bundle: Bundle,
    held: Held,
}

/// The bytes a bundle's shape names: a lookup holds no schema.
enum Held {
    Table { component: Vec<u8>, schema: String },
    Lookup { component: Vec<u8> },
}

impl Files {
    /// The bundle at `dir`.
    ///
    /// # Errors
    /// Each file that cannot be read, a manifest that does not parse, and a path a link resolves
    /// outside `dir`.
    pub fn read(dir: &Path) -> Result<Self, String> {
        let manifest = dir.join(MANIFEST);
        let text = std::fs::read_to_string(&manifest)
            .map_err(|err| format!("{} is unreadable: {err}", manifest.display()))?;
        let bundle: Bundle = toml::from_str(&text)
            .map_err(|err| format!("{}: {}", manifest.display(), err.message()))?;
        let component = |path: &str| {
            let path = inside(dir, path)?;
            std::fs::read(&path)
                .map_err(|err| format!("its component {} is unreadable: {err}", path.display()))
        };
        let held = match bundle.shape() {
            Shape::Table {
                component: wasm,
                schema,
            } => {
                let component = component(wasm.as_str())?;
                let schema = inside(dir, schema.as_str())?;
                let schema = std::fs::read_to_string(&schema).map_err(|err| {
                    format!("its schema {} is unreadable: {err}", schema.display())
                })?;
                Held::Table { component, schema }
            }
            Shape::Lookup { component: wasm } => Held::Lookup {
                component: component(wasm.as_str())?,
            },
        };
        Ok(Self { bundle, held })
    }

    /// The component's bytes.
    #[must_use]
    pub fn component(&self) -> &[u8] {
        match &self.held {
            Held::Table { component, .. } | Held::Lookup { component } => component,
        }
    }

    /// The files as the host loads them.
    #[must_use]
    pub fn loadable(&self) -> suzatary_plugin::Files<'_> {
        match &self.held {
            Held::Table { component, schema } => {
                suzatary_plugin::Files::Table { component, schema }
            }
            Held::Lookup { component } => suzatary_plugin::Files::Lookup { component },
        }
    }

    /// The pin these files would be declared by, coming `from`.
    #[must_use]
    pub fn pin(&self, from: Whence) -> Pin {
        match &self.held {
            Held::Table { component, schema } => Pin::Table {
                from,
                component: Digest::of(component),
                schema: Digest::of(schema.as_bytes()),
            },
            Held::Lookup { component } => Pin::Lookup {
                from,
                component: Digest::of(component),
            },
        }
    }

    /// `manifest`'s bundle under `roots`, refused when a file is not the one it pins.
    ///
    /// # Errors
    /// Each refusal of [`Files::read`], a component or a schema of another digest, and a
    /// bundle of another shape than its pin.
    pub fn pinned(manifest: &Manifest, roots: &Roots) -> Result<Self, String> {
        let pinned = manifest.pin();
        let dir = pinned.from().dir(roots, manifest.name());
        let files = Self::read(&dir)?;
        let found = files.pin(pinned.from().clone());
        let mut digests = vec![("component", pinned.component(), found.component())];
        match (pinned, &found) {
            (Pin::Table { schema: held, .. }, Pin::Table { schema, .. }) => {
                digests.push(("schema", held, schema));
            }
            (Pin::Lookup { .. }, Pin::Lookup { .. }) => {}
            (Pin::Table { .. }, Pin::Lookup { .. }) | (Pin::Lookup { .. }, Pin::Table { .. }) => {
                return Err(format!(
                    "its bundle in {} names a schema or none, and the instance pins the other",
                    dir.display()
                ));
            }
        }
        for (what, pinned, found) in digests {
            if pinned != found {
                return Err(format!(
                    "its {what} in {} is {found}, and the instance pins {pinned}",
                    dir.display()
                ));
            }
        }
        Ok(files)
    }
}

/// Every bundle directly under the release's directory `root`, pinned as a template pins it,
/// with its setup. A directory that holds no bundle, or one not named as a plugin is, is no
/// bundle of the release.
#[must_use]
pub fn release(root: &Path) -> Release {
    let entries = std::fs::read_dir(root).into_iter().flatten().flatten();
    let bundles: BTreeMap<PluginName, Shipped> = entries
        .filter_map(|entry| {
            let name = PluginName::parse(entry.file_name().to_str()?).ok()?;
            let files = Files::read(&entry.path()).ok()?;
            let pin = files.pin(Whence::Release(name.clone()));
            let setup = files.bundle.setup().cloned();
            Some((name, Shipped { pin, setup }))
        })
        .collect();
    Release::new(bundles)
}

/// `relative` under `root`, once every link in it is followed: a manifest's path is plain
/// segments, and this refuses one that a link inside the root turns into a path outside it.
fn inside(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let base = root
        .canonicalize()
        .map_err(|err| format!("its bundle's root {} is unreadable: {err}", root.display()))?;
    let path = base
        .join(relative)
        .canonicalize()
        .map_err(|err| format!("{relative} is unreadable under {}: {err}", root.display()))?;
    if path.starts_with(&base) {
        Ok(path)
    } else {
        Err(format!(
            "{relative} resolves outside {}, and a bundle is read only from under its root",
            root.display()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bundle is loaded only as the bytes its table pins: the same files pinned are read, and
    /// a component or a schema of another digest is refused by name, wherever the bundle comes
    /// from.
    #[test]
    fn a_bundle_is_read_only_as_the_bytes_its_table_pins() {
        let scratch = suzatary_testkit::scratch("bundled");
        let dir = scratch.path().join("plugins/mine");
        std::fs::create_dir_all(&dir).expect("a bundle directory");
        std::fs::write(
            dir.join(MANIFEST),
            "name = \"mine\"\ncomponent = \"mine.wasm\"\nschema = \"mine.schema\"\n",
        )
        .expect("a manifest");
        std::fs::write(dir.join("mine.wasm"), b"component").expect("a component");
        std::fs::write(dir.join("mine.schema"), "schema").expect("a schema");
        let roots = Roots {
            release: scratch.path().join("release"),
            fetched: scratch.path().join("fetched-"),
            data: scratch.path().to_path_buf(),
        };
        let from = Whence::parse("data:plugins/mine").expect("a whence");
        let pinned = Files::read(&dir).expect("the bundle").pin(from.clone());
        let manifest = |pin: Pin| Manifest::declare("mine", pin, &[]).expect("a manifest");
        assert!(Files::pinned(&manifest(pinned.clone()), &roots).is_ok());
        let table = |from: Whence, component: &[u8], schema: &[u8]| Pin::Table {
            from,
            component: Digest::of(component),
            schema: Digest::of(schema),
        };
        for (what, pin) in [
            (
                "component",
                table(from.clone(), b"another component", b"schema"),
            ),
            (
                "schema",
                table(from.clone(), b"component", b"another schema"),
            ),
        ] {
            let refused = Files::pinned(&manifest(pin), &roots)
                .map(|_| ())
                .expect_err(what);
            assert!(refused.starts_with(&format!("its {what} in ")), "{refused}");
        }
        let elsewhere = table(
            Whence::parse("release:mine").expect("a whence"),
            b"component",
            b"schema",
        );
        assert!(
            Files::pinned(&manifest(elsewhere), &roots).is_err(),
            "the same pins name no bundle under the release"
        );
    }
}
