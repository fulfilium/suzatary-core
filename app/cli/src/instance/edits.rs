//! The edits to the instance file, every one made under one lock.

use std::path::{Path, PathBuf};

use suzatary_connect::connect::Connection;
use suzatary_connect::settings::EditError;
use suzatary_health::health::plugin::PluginName;
use suzatary_services::plugin::{Manifest, Release, Roots, Shipped};

/// The lock every edit of the instance file holds from read to write, across processes
/// (`suzatary instance set` takes it too): an `flock` on a sidecar, never on the file itself,
/// which every write renames a new file over.
pub fn editing(path: &Path) -> Result<suzatary_os::durable::Held, EditError> {
    let mut sidecar = path.as_os_str().to_owned();
    sidecar.push(".lock");
    suzatary_os::durable::hold(Path::new(&sidecar))
        .map_err(|failed| EditError::Io(format!("locking the instance file: {failed}")))
}

/// Edits through `toml_edit`, not the serde `File`, whose round trip drops the operator's comments.
pub struct InstanceEdits {
    path: PathBuf,
    /// The release's bundles, which a plugin's first table is pinned to.
    release: Release,
}

impl InstanceEdits {
    #[must_use]
    pub fn new(path: PathBuf, release: Release) -> Self {
        Self { path, release }
    }

    /// The edits of `instance`'s file, with the bundles its release ships and those its tables
    /// admit, as this process finds them.
    #[must_use]
    pub fn of(instance: &super::Instance) -> Self {
        use crate::commands::plugin::{Bundles, bundled, components, roots};
        let release = bundled::release(&components(instance, None));
        let release = release.admitting(admitted(
            &instance.plugins.manifests,
            &roots(instance, &Bundles::default()),
        ));
        #[cfg(feature = "fixture")]
        let release = crate::commands::fixture::shipping_the_calendar(release);
        Self::new(instance.path.clone(), release)
    }

    fn read_text(&self) -> Result<String, EditError> {
        std::fs::read_to_string(&self.path).map_err(|failed| EditError::Io(failed.to_string()))
    }

    /// Under the lock: read once, apply `edit`, replace the file whole (a reader sees old or new);
    /// an unchanged text is not written.
    fn edit(
        &self,
        edit: impl FnOnce(&Path, &str) -> Result<String, EditError>,
    ) -> Result<(), EditError> {
        use suzatary_os::durable;
        let _held = editing(&self.path)?;
        let text = self.read_text()?;
        let edited = edit(&self.path, &text)?;
        if edited != text {
            durable::replace(&self.path, edited.as_bytes(), durable::Mode::Kept)
                .map_err(|failed| EditError::Io(failed.to_string()))?;
        }
        Ok(())
    }
}

/// The bundle each of `manifests` pins, with the setup its files declare, by the bundle's own
/// name. A table whose files are not the ones it pins admits nothing.
fn admitted(manifests: &[Manifest], roots: &Roots) -> Vec<(PluginName, Shipped)> {
    manifests
        .iter()
        .filter_map(|manifest| {
            let files = crate::commands::plugin::bundled::Files::pinned(manifest, roots).ok()?;
            let shipped = files.shipped(manifest.pin().clone())?;
            Some((manifest.pin().from.bundle().clone(), shipped))
        })
        .collect()
}

impl suzatary_connect::settings::Configuration for InstanceEdits {
    fn declared(&self) -> Result<suzatary_connect::connect::Declared, EditError> {
        super::connections::declared(&self.path, &self.read_text()?, &self.release)
    }

    fn release(&self) -> Release {
        self.release.clone()
    }
}

impl suzatary_connect::settings::Edits for InstanceEdits {
    fn allow_web(
        &self,
        rule: &suzatary_services::web::AllowRule,
    ) -> Result<(), suzatary_connect::settings::EditError> {
        self.allow("web_allow", &rule.to_string())
    }

    fn allow_drive(
        &self,
        folder: &suzatary_base::drive_path::DrivePath,
    ) -> Result<(), suzatary_connect::settings::EditError> {
        self.allow("drive_allow", &folder.to_string())
    }

    fn add_connection(
        &self,
        connection: &Connection,
    ) -> Result<(), suzatary_connect::settings::EditError> {
        self.edit(|path, text| super::connections::add(path, text, connection, &self.release))
    }

    fn remove_connection(
        &self,
        connection: &Connection,
    ) -> Result<(), suzatary_connect::settings::EditError> {
        self.edit(|path, text| super::connections::remove(path, text, connection, &self.release))
    }

    fn add_origin(
        &self,
        plugin: &suzatary_health::health::plugin::PluginName,
        origin: &suzatary_health::health::plugin::Origin,
    ) -> Result<(), suzatary_connect::settings::EditError> {
        self.edit(|path, text| {
            super::connections::add_origin(path, text, plugin, origin, &self.release)
        })
    }
}

impl InstanceEdits {
    /// Append `text` to the `[secretary]` list `key`, once.
    fn allow(&self, key: &str, text: &str) -> Result<(), EditError> {
        self.edit(|_, file| {
            let mut doc = super::text::parse(file)?;
            let secretary = super::text::table_mut(&mut doc, "secretary")?;
            super::text::push_once(secretary, key, text)?;
            Ok(doc.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::plugin::bundled::{Files, MANIFEST};
    use suzatary_connect::connect::{Connection, TemplateId, template};
    use suzatary_services::plugin::{Whence, World};

    /// The bytes of a component that exports the source interface, as an empty instance.
    fn a_source() -> Vec<u8> {
        let name = format!("suzatary:plugin/sync@{}", suzatary_plugin::CONTRACT);
        let length = u8::try_from(name.len()).expect("a short name");
        [
            b"\0asm\x0d\0\x01\0".as_slice(),
            &[5, 3, 1, 1, 0],
            &[11, length + 6, 1, 0, length],
            name.as_bytes(),
            &[5, 0, 0],
        ]
        .concat()
    }

    /// A bundle an instance pins from the plugins repository is offered its setup, and a connect
    /// for it parses, with no copy of it in the release.
    #[test]
    fn an_admitted_bundle_from_a_plugins_pin_is_connected_by_its_setup() {
        let scratch = suzatary_testkit::scratch("admitted-setup");
        let dir = scratch.path().join("fetched-plugin-weather/weather");
        std::fs::create_dir_all(&dir).expect("a bundle directory");
        std::fs::write(
            dir.join(MANIFEST),
            "name = \"weather\"\ncomponent = \"weather.wasm\"\nschema = \"weather.schema\"\n\
             [setup]\ngroup = \"plugins\"\ntitle = \"a weather source\"\norigins = []\n\
             params = [{ name = \"label\", kind = \"label\" }]\n\
             steps = [{ secret = \"PLUGIN_WEATHER_{label}\", purpose = [\"read\"], \
             label = \"your {label} key\", text = \"The key.\" }]\n",
        )
        .expect("a manifest");
        std::fs::write(dir.join("weather.wasm"), a_source()).expect("a component");
        std::fs::write(dir.join("weather.schema"), "schema").expect("a schema");
        let roots = Roots {
            release: scratch.path().join("release"),
            fetched: scratch.path().join("fetched-"),
            data: scratch.path().to_path_buf(),
        };
        let from = Whence::parse(&format!("plugins:{}#weather", "ab".repeat(20))).expect("a pin");
        let pin = Files::read(&dir).expect("the bundle").pin(from);
        let table = Manifest::declare("weather", pin, &[]).expect("a table");

        let release = Release::default().admitting(admitted(std::slice::from_ref(&table), &roots));

        let weather = PluginName::known("weather");
        assert_eq!(release.pin(&weather), Some(table.pin()));
        assert_eq!(release.world(table.pin()), Some(World::Source));
        template(&release, &TemplateId::Bundle(weather)).expect("its template is offered");
        Connection::parse("weather", &["home".to_owned()])
            .and_then(|connection| connection.shipped(&release))
            .expect("a connect for it parses");
    }
}
