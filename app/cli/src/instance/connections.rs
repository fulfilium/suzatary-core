//! Each edit writes the tables the [`Declared`] algebra asks for with `toml_edit`, so every other
//! byte stays, and reads the result back: a text that does not read as the algebra said is
//! refused, never written.

use std::path::Path;

use suzatary_connect::connect::{Connection, Declared, Fragment, Params, Table};
use suzatary_connect::settings::EditError;
use suzatary_health::health::plugin::{Origin, PluginName};
use suzatary_services::plugin::Release;
use toml_edit::{ArrayOfTables, DocumentMut, Item, TableLike, Value};

pub(crate) fn add(
    path: &Path,
    text: &str,
    connection: &Connection,
    release: &Release,
) -> Result<String, EditError> {
    let before = declared(path, text, release)?;
    let expected = before.with(connection)?;
    let connection = &connection.clone().shipped(release)?;
    let moved = before.connections().contains_key(&connection.key());
    let mut doc = parse(text)?;
    match (&connection.template().table, connection.params()) {
        (Table::Account(kind), _) => {
            let account = kind.account(connection.params())?;
            let spelled = toml::to_string(&account)
                .map_err(|failed| EditError::Malformed(failed.to_string()))?;
            let table = parse(&spelled)?.as_table().clone();
            let mail = table_mut(&mut doc, "mail")?;
            if moved {
                let sync = table
                    .get("sync")
                    .and_then(Item::as_value)
                    .cloned()
                    .ok_or_else(|| not_a("mail.accounts.sync", "string"))?;
                resync(mail, &connection.key().name, &sync)?;
            } else {
                append(mail, "accounts", table)?;
            }
        }
        (Table::Plugin(fragment, account), Params::Plugin { email, choice }) => {
            let held = (fragment, account);
            add_plugin_account(&mut doc, (&before, release), held, (email, Some(choice)))?;
        }
        (Table::Plugin(fragment, account), Params::Address(email)) => {
            add_plugin_account(
                &mut doc,
                (&before, release),
                (fragment, account),
                (email, None),
            )?;
        }
        (Table::Link(fragment), _) => {
            let credential = link(connection)?;
            let plugins = plugins_mut(&mut doc)?;
            let held = plugins
                .iter()
                .position(|plugin| named(plugin, fragment.plugin.as_str()));
            if let Some(plugin) = held.and_then(|at| plugins.get_mut(at)) {
                push(plugin, "credentials", &credential)?;
            } else {
                let pin = fragment.manifest(release)?.pin().clone();
                let mut plugin = toml_edit::Table::new();
                plugin["name"] = toml_edit::value(fragment.plugin.as_str());
                plugin["from"] = toml_edit::value(pin.from.to_string());
                plugin["component"] = toml_edit::value(pin.component.to_string());
                plugin["schema"] = toml_edit::value(pin.schema.to_string());
                plugin["origins"] = toml_edit::value(
                    fragment
                        .origins
                        .iter()
                        .map(ToString::to_string)
                        .collect::<toml_edit::Array>(),
                );
                push(&mut plugin, "credentials", &credential)?;
                plugins.push(plugin);
            }
        }
        (Table::Folder, _) => push(
            table_mut(&mut doc, "secretary")?,
            "drive_allow",
            &connection.key().name,
        )?,
        (Table::Channel(channel), _) => {
            push(table_mut(&mut doc, "notify")?, "channels", channel.as_str())?;
        }
        // The algebra refused these before any text was touched.
        (Table::Always | Table::Model | Table::Plugin(..), _) => {}
    }
    written(path, &doc, &expected)
}

/// `text` without `connection`'s table; a plugin's manifest stays, as the algebra keeps it.
pub(crate) fn remove(
    path: &Path,
    text: &str,
    connection: &Connection,
    release: &Release,
) -> Result<String, EditError> {
    let before = declared(path, text, release)?;
    let expected = before.without(connection)?;
    let connection = &connection.clone().shipped(release)?;
    let mut doc = parse(text)?;
    let key = connection.key();
    match &connection.template().table {
        Table::Account(_) => {
            let mail = table_mut(&mut doc, "mail")?;
            let left = take(mail, "accounts", |held| {
                held.get("email").and_then(Item::as_str) == Some(key.name.as_str())
            })?;
            // The roster is a required key: none left is the empty list, spelled.
            if left == 0 {
                mail.insert("accounts", toml_edit::value(toml_edit::Array::new()));
            }
        }
        Table::Plugin(..) => {
            let read_by = before.table_of(&key.name).map(str::to_owned);
            let mail = table_mut(&mut doc, "mail")?;
            let left = take(mail, "accounts", |held| {
                held.get("email").and_then(Item::as_str) == Some(key.name.as_str())
            })?;
            if left == 0 {
                mail.insert("accounts", toml_edit::value(toml_edit::Array::new()));
            }
            let plugins = plugins_mut(&mut doc)?;
            plugins.retain(|held| read_by.as_deref().is_none_or(|table| !named(held, table)));
        }
        Table::Link(fragment) => {
            let name = link(connection)?;
            for plugin in plugins_mut(&mut doc)?
                .iter_mut()
                .filter(|plugin| named(plugin, fragment.plugin.as_str()))
            {
                pull(plugin, "credentials", |held| held == name)?;
            }
        }
        Table::Folder => pull_top(&mut doc, "secretary", "drive_allow", |held| {
            held.parse::<suzatary_base::drive_path::DrivePath>()
                .is_ok_and(|folder| folder.to_string() == key.name)
        })?,
        Table::Channel(channel) => {
            pull_top(&mut doc, "notify", "channels", |held| {
                held == channel.as_str()
            })?;
        }
        Table::Always | Table::Model => {}
    }
    written(path, &doc, &expected)
}

/// `text` with `plugin` allowed to reach `origin`; the same text when it already may.
pub(crate) fn add_origin(
    path: &Path,
    text: &str,
    plugin: &PluginName,
    origin: &Origin,
    release: &Release,
) -> Result<String, EditError> {
    let before = declared(path, text, release)?;
    let expected = before.with_origin(plugin, origin)?;
    if expected == before {
        return Ok(text.to_owned());
    }
    let mut doc = parse(text)?;
    let table = plugins_mut(&mut doc)?
        .iter_mut()
        .find(|held| named(held, plugin.as_str()))
        .ok_or_else(|| not_a("plugins", "table naming the plugin"))?;
    match table.get_mut("origins") {
        Some(Item::Value(Value::Array(origins))) => origins.push(origin.to_string()),
        Some(_) => return Err(not_a("plugins.origins", "list")),
        None => {
            table["origins"] = toml_edit::value(toml_edit::Array::from_iter([origin.to_string()]));
        }
    }
    written(path, &doc, &expected)
}

/// The tables connections are read from, by [`super::Instance::declared`] over `text`, read
/// under `release`.
pub(crate) fn declared(path: &Path, text: &str, release: &Release) -> Result<Declared, EditError> {
    let file: super::File =
        toml::from_str(text).map_err(|failed| EditError::Malformed(failed.to_string()))?;
    // The tables are the file's alone, so any environment roots them the same.
    super::Instance::of(path, file, &crate::paths::Env::under("/", "/"))
        .map(|instance| Declared {
            release: release.clone(),
            ..instance.declared()
        })
        .map_err(|failed| EditError::Malformed(format!("{failed:#}")))
}

/// Appends the `[[plugins]]` table of a plugin account and the roster entry that names it.
fn add_plugin_account(
    doc: &mut DocumentMut,
    (before, release): (&Declared, &Release),
    (fragment, account): (&Fragment, &suzatary_services::plugin::Account),
    (email, choice): (&suzatary_mail::mail::address::EmailAddress, Option<&str>),
) -> Result<(), EditError> {
    let table = (before.new_table(&fragment.plugin))
        .ok_or_else(|| not_a("plugins", "list with room for another table"))?;
    let plugin = fragment.account_table(release, account, (&table, choice))?;
    let listed = toml::Table::from_iter([(
        "plugins".to_owned(),
        toml::Value::Array(vec![toml::Value::Table(plugin)]),
    )]);
    let spelled =
        toml::to_string(&listed).map_err(|failed| EditError::Malformed(failed.to_string()))?;
    let spelled = parse(&spelled)?;
    let first = spelled
        .get("plugins")
        .and_then(Item::as_array_of_tables)
        .and_then(|tables| tables.get(0))
        .ok_or_else(|| not_a("plugins", "list of tables"))?;
    plugins_mut(doc)?.push(first.clone());
    let entry = Fragment::account_entry(&table, email, account.kept_for(choice));
    let entry =
        toml::to_string(&entry).map_err(|failed| EditError::Malformed(failed.to_string()))?;
    append(
        table_mut(doc, "mail")?,
        "accounts",
        parse(&entry)?.as_table().clone(),
    )?;
    Ok(())
}

fn parse(text: &str) -> Result<DocumentMut, EditError> {
    text.parse()
        .map_err(|failed: toml_edit::TomlError| EditError::Malformed(failed.to_string()))
}

fn written(path: &Path, doc: &DocumentMut, expected: &Declared) -> Result<String, EditError> {
    let text = doc.to_string();
    if declared(path, &text, &expected.release)? == *expected {
        Ok(text)
    } else {
        Err(EditError::Malformed(
            "the edit would not read back as the tables it was to leave".to_owned(),
        ))
    }
}

fn link(connection: &Connection) -> Result<String, EditError> {
    connection
        .secrets()
        .into_iter()
        .next()
        .ok_or_else(|| EditError::Malformed(format!("{} names no link", connection.key())))
}

fn not_a(key: &str, what: &str) -> EditError {
    EditError::Malformed(format!("{key} is present but is not a {what}"))
}

fn named(plugin: &toml_edit::Table, name: &str) -> bool {
    plugin.get("name").and_then(Item::as_str) == Some(name)
}

/// The top-level table `key`, made at the end of the file when it has none.
fn table_mut<'d>(doc: &'d mut DocumentMut, key: &str) -> Result<&'d mut dyn TableLike, EditError> {
    doc.entry(key)
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or_else(|| not_a(key, "table"))
}

/// `[[plugins]]`, made at the end of the file when it has none.
fn plugins_mut(doc: &mut DocumentMut) -> Result<&mut ArrayOfTables, EditError> {
    doc.entry("plugins")
        .or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new()))
        .as_array_of_tables_mut()
        .ok_or_else(|| not_a("plugins", "list of tables"))
}

/// `table` appended to the list of tables `key` of `parent`, as that list is spelled (tables,
/// or one inline list), made as tables when absent.
fn append(parent: &mut dyn TableLike, key: &str, table: toml_edit::Table) -> Result<(), EditError> {
    match parent.get_mut(key) {
        Some(Item::ArrayOfTables(list)) => list.push(table),
        Some(Item::Value(Value::Array(list))) => {
            list.push(Value::InlineTable(table.into_inline_table()));
        }
        Some(_) => return Err(not_a(key, "list of tables")),
        None => {
            let mut list = ArrayOfTables::new();
            list.push(table);
            parent.insert(key, Item::ArrayOfTables(list));
        }
    }
    Ok(())
}

/// Sets the `sync` of the account `email`, keeping its comments and other keys.
fn resync(mail: &mut dyn TableLike, email: &str, sync: &Value) -> Result<(), EditError> {
    let held = |account: &dyn TableLike| account.get("email").and_then(Item::as_str) == Some(email);
    let set = |account: &mut dyn TableLike| {
        if let Some(Item::Value(value)) = account.get_mut("sync") {
            let decor = value.decor().clone();
            *value = sync.clone();
            *value.decor_mut() = decor;
        }
    };
    match mail.get_mut("accounts") {
        Some(Item::ArrayOfTables(list)) => list
            .iter_mut()
            .filter(|account| held(*account))
            .for_each(|account| set(account)),
        Some(Item::Value(Value::Array(list))) => list
            .iter_mut()
            .filter_map(Value::as_inline_table_mut)
            .filter(|account| held(*account))
            .for_each(|account| set(account)),
        _ => return Err(not_a("mail.accounts", "list of tables")),
    }
    Ok(())
}

/// Removes every table `is` picks from the list `key`; answers how many are left.
fn take(
    parent: &mut dyn TableLike,
    key: &str,
    is: impl Fn(&dyn TableLike) -> bool,
) -> Result<usize, EditError> {
    match parent.get_mut(key) {
        Some(Item::ArrayOfTables(list)) => {
            list.retain(|held| !is(held));
            Ok(list.len())
        }
        Some(Item::Value(Value::Array(list))) => {
            list.retain(|held| !held.as_inline_table().is_some_and(|held| is(held)));
            Ok(list.len())
        }
        _ => Err(not_a(key, "list of tables")),
    }
}

/// `text` appended to the list of strings `key` of `parent`, made when absent.
fn push(parent: &mut dyn TableLike, key: &str, text: &str) -> Result<(), EditError> {
    parent
        .entry(key)
        .or_insert(toml_edit::value(toml_edit::Array::new()))
        .as_array_mut()
        .ok_or_else(|| not_a(key, "list"))?
        .push(text);
    Ok(())
}

/// Removes every string `is` picks from the list `key`; a list left empty goes.
fn pull(parent: &mut dyn TableLike, key: &str, is: impl Fn(&str) -> bool) -> Result<(), EditError> {
    let list = parent
        .get_mut(key)
        .and_then(Item::as_array_mut)
        .ok_or_else(|| not_a(key, "list"))?;
    list.retain(|value| !value.as_str().is_some_and(&is));
    if list.is_empty() {
        parent.remove(key);
    }
    Ok(())
}

/// [`pull`] from the top-level table `table`, which goes too when it is left empty.
fn pull_top(
    doc: &mut DocumentMut,
    table: &str,
    key: &str,
    is: impl Fn(&str) -> bool,
) -> Result<(), EditError> {
    let held = table_mut(doc, table)?;
    pull(held, key, is)?;
    if held.is_empty() {
        doc.remove(table);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use proptest::prelude::*;
    use suzatary_connect::connect::{Connection, Params, TemplateId};
    use suzatary_health::health::Refused;
    use suzatary_mail::mail::address::EmailAddress;

    use super::*;

    /// The required tables, as an operator wrote them, comments and all.
    const BASE: &str = r#"# Ada's box, by hand.
repo = "/tmp/suzatary-connections"
data = "/tmp/suzatary-connections"

[signatures]
root = "836884e1723c7b17f8b87e76a0272f012de6cff08f134eb9dcdb2670695b1818"

[[chains]]
name = "life"
events = "events"
untrusted = []
actors = ["ada", "triage"]
owner = "ada"

[web]
viewers = ["her@example.test"]
app_url = "https://example.test"

[web.act_as]
"her@example.test" = "ada"

[web.serving]
host = "127.0.0.1"
port = 8787
tls_dir = "/var/lib/suzatary/tls"
dist = "web/dist"
briefings = "briefings"

[categories]
work = 0

[mail]
root = "Mail"
state = "state.json"
notmuch = "notmuch"
mbsyncrc = "mbsyncrc"
last_sync = "/tmp/suzatary-connections-last-sync.json"
heartbeat = ".local/state/triage-heartbeat"

# The first account, kept by hand.
[[mail.accounts]]
email = "her@example.test"
subdir = "her-at-example-test"
sync = "gmail"
"#;

    /// The calendar's plugin as a file may hold it: none, by hand with a link, or as its template.
    const ICS: [&str; 3] = [
        "",
        "\n# a calendar, by hand\n[[plugins]]\nname = \"ics\"\nfrom = \"data:plugins/mine\"\ncomponent = \"sha256:0000000000000000000000000000000000000000000000000000000000000000\"\nschema = \"sha256:1111111111111111111111111111111111111111111111111111111111111111\"\norigins = [\"https://calendar.example.test\"]\ncredentials = [\"PLUGIN_ICS_HOME\"]\n",
        "\n[[plugins]]\nname = \"ics\"\nfrom = \"release:ics\"\ncomponent = \"sha256:0000000000000000000000000000000000000000000000000000000000000000\"\nschema = \"sha256:1111111111111111111111111111111111111111111111111111111111111111\"\norigins = [\"https://outlook.office365.com\"]\n",
    ];

    /// Tables a file may hold beside the required ones, each spelled as a person might.
    const MORE: [&str; 4] = [
        "\n[secretary]\nmodel = \"claude-opus-5-5\" # pinned\ndrive_allow = [\n    \"/Documents\",\n]\n",
        "\n[notify]\nchannels = [\"fcm\"]\n",
        "\n[[plugins]]\nname = \"dueday\"\nfrom = \"data:plugins/dueday\"\ncomponent = \"sha256:0000000000000000000000000000000000000000000000000000000000000000\"\nschema = \"sha256:1111111111111111111111111111111111111111111111111111111111111111\"\norigins = [\"https://dueday.example.test\"]\n",
        "\n[persona]\ncity = \"Springfield\" # the owner's\n",
    ];

    fn path() -> PathBuf {
        suzatary_testkit::this_test().join("connections-instance.toml")
    }

    /// The release as these files pin it: an `ics` bundle, whose digests the tables above spell.
    fn release() -> Release {
        let ics = PluginName::parse("ics").expect("a name");
        let pin = suzatary_services::plugin::Pin {
            from: suzatary_services::plugin::Whence::Release(ics.clone()),
            component: suzatary_services::plugin::Digest::parse(
                "sha256:0000000000000000000000000000000000000000000000000000000000000000",
            )
            .expect("a digest"),
            schema: suzatary_services::plugin::Digest::parse(
                "sha256:1111111111111111111111111111111111111111111111111111111111111111",
            )
            .expect("a digest"),
        };
        let bundle: suzatary_services::plugin::Bundle =
            toml::from_str(include_str!("../../../plugin-ics/plugin.toml"))
                .expect("the ics bundle");
        let setup = bundle.setup().cloned();
        Release::new([(ics, suzatary_services::plugin::Shipped { pin, setup })].into())
    }

    fn file() -> impl Strategy<Value = String> {
        (
            proptest::sample::subsequence(MORE.to_vec(), 0..=MORE.len()),
            proptest::sample::select(ICS.to_vec()),
        )
            .prop_map(|(more, ics)| format!("{BASE}{}{ics}", more.concat()))
    }

    fn email() -> impl Strategy<Value = EmailAddress> {
        "[a-c]{1,3}@example\\.test".prop_map(|text| EmailAddress::new(&text).expect("an address"))
    }

    fn connection() -> impl Strategy<Value = Connection> {
        let made = |id: TemplateId, params: Params| {
            Connection::new(id.template(), params).expect("its shape")
        };
        prop_oneof![
            "/[A-Za-z]{1,6}".prop_map(move |folder| made(
                TemplateId::DriveCli,
                Params::Folder(folder.parse().expect("a folder"))
            )),
            "[A-Za-z]{1,6}( [a-z]{1,3})?".prop_map(move |label| made(
                TemplateId::Bundle(PluginName::parse("ics").expect("a name")),
                Params::Label(suzatary_health::health::Label::parse(&label).expect("a label"))
            )),
            email().prop_map(move |email| made(TemplateId::Gmail, Params::Address(email))),
            email().prop_map(move |email| made(TemplateId::Google, Params::Address(email))),
            email().prop_map(move |email| made(TemplateId::Proton, Params::Address(email))),
            Just(made(TemplateId::Ntfy, Params::Nothing)),
            Just(made(TemplateId::Fcm, Params::Nothing)),
        ]
    }

    fn edited() -> impl Strategy<Value = String> {
        (file(), proptest::collection::vec(connection(), 0..4)).prop_map(|(file, connections)| {
            connections.iter().fold(file, |text, connection| {
                add(&path(), &text, connection, &release()).unwrap_or(text)
            })
        })
    }

    /// `after` is `before` with one run of text inserted: nothing else in the file moved.
    fn one_insertion(before: &str, after: &str) -> bool {
        let head = before
            .bytes()
            .zip(after.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        let tail = before[head..]
            .bytes()
            .rev()
            .zip(after[head..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        head + tail == before.len() && after.len() >= before.len()
    }

    proptest! {
        /// A plugin's manifest the add declared stays after the remove.
        #[test]
        fn an_add_and_its_remove_leave_the_file_as_it_was(text in edited(), connection in connection()) {
            let before = declared(&path(), &text, &release()).expect("the file reads");
            match add(&path(), &text, &connection, &release()) {
                // A move changes one account's sync and nothing else.
                Ok(moved) if before.connections().contains_key(&connection.key()) => {
                    prop_assert_eq!(
                        declared(&path(), &moved, &release()),
                        before.with(&connection).map_err(EditError::from)
                    );
                    prop_assert_eq!(moved.len(), text.len() + "google".len() - "gmail".len());
                }
                Ok(added) => {
                    prop_assert!(one_insertion(&text, &added), "--- before\n{text}\n--- after\n{added}");
                    let with = before.with(&connection).expect("the algebra agrees");
                    prop_assert_eq!(declared(&path(), &added, &release()), Ok(with.clone()));
                    let removed = remove(&path(), &added, &connection, &release()).expect("it removes");
                    prop_assert_eq!(declared(&path(), &removed, &release()), with.without(&connection).map_err(EditError::from));
                    if with.plugins.len() == before.plugins.len() {
                        prop_assert_eq!(&removed, &text);
                    }
                    let again = add(&path(), &removed, &connection, &release()).expect("it adds again");
                    prop_assert_eq!(remove(&path(), &again, &connection, &release()), Ok(removed.clone()));
                    prop_assert_eq!(
                        add(&path(), &added, &connection, &release()),
                        Err(EditError::Connection(Refused::Duplicate(
                            connection.clone().shipped(&release()).expect("shipped").called()
                        )))
                    );
                }
                Err(refused) => prop_assert_eq!(before.with(&connection).err().map(EditError::from), Some(refused)),
            }
        }

        #[test]
        fn a_grant_inserts_one_origin_once(text in edited(), host in "[a-z]{1,8}") {
            let ics = PluginName::parse("ics").expect("a name");
            let origin = Origin::parse(&format!("https://{host}.example.test")).expect("an origin");
            match add_origin(&path(), &text, &ics, &origin, &release()) {
                Ok(granted) => {
                    prop_assert!(one_insertion(&text, &granted));
                    prop_assert_eq!(add_origin(&path(), &granted, &ics, &origin, &release()), Ok(granted.clone()));
                    let declared = declared(&path(), &granted, &release()).expect("it reads");
                    prop_assert!(declared.plugins.iter().any(|plugin| plugin.allows(&origin)));
                }
                Err(refused) => prop_assert_eq!(refused, EditError::Connection(Refused::NoPlugin("ics".to_owned()))),
            }
        }
    }

    #[test]
    fn a_first_calendar_declares_its_plugin_and_its_last_leaves_it_bare() {
        let work = Connection::parse("ics", &["Work".to_owned()]).expect("a calendar");
        let added = add(&path(), BASE, &work, &release()).expect("added");
        assert!(added.starts_with(BASE), "{added}");
        assert!(
            added.contains("credentials = [\"PLUGIN_ICS_WORK\"]"),
            "{added}"
        );
        assert_eq!(
            remove(&path(), &added, &work, &release()),
            Ok(format!("{BASE}{}", ICS[2]))
        );
    }

    /// A bundle whose setup is a plugin account: one device-code grant per slot, whose endpoints
    /// name the chosen authority.
    const MICROSOFT: &str = r#"
name = "microsoft"
component = "microsoft.wasm"
schema = "microsoft.schema"

[setup]
group = "mail"
title = "a Microsoft account"
origins = ["https://graph.example.test"]
servers = ["imap.example.test:993"]
params = [{ name = "address", kind = "address" }, { name = "authority", kind = "choice", options = ["organizations", "consumers"] }]
steps = [
  { choice = "authority", label = "its kind", text = "Work or personal." },
  { consent = "PLUGIN_MICROSOFT_IMAP", label = "read", text = "Sign in.", purpose = ["read"], server = "imap.example.test:993", flow = { kind = "device-code", client-id = "client-1", scope = "s", token = "https://login.example.test/{authority}/token", device = "https://login.example.test/{authority}/devicecode" } },
  { consent = "PLUGIN_MICROSOFT_CALENDAR", label = "calendar", text = "Sign in.", purpose = ["read", "send"], origin = "https://graph.example.test", paths = ["/v1.0/"], flow = { kind = "device-code", client-id = "client-1", scope = "s", token = "https://login.example.test/{authority}/token", device = "https://login.example.test/{authority}/devicecode" } },
]
"#;

    /// A plugin account is written as a table of grants in the plugin's namespace and a roster
    /// entry; the chosen option is in each grant's endpoints, is read back as the account's
    /// choice, and leaves with the account.
    #[test]
    fn a_plugin_account_writes_its_table_with_the_chosen_option() {
        let release = release().or_shipping(Release::default().shipping(MICROSOFT));
        let account = |choice: &str| {
            Connection::parse(
                "microsoft",
                &["ada@example.test".to_owned(), choice.to_owned()],
            )
            .expect("an account")
        };
        let added = add(&path(), BASE, &account("consumers"), &release).expect("added");
        assert_eq!(
            added.matches("login.example.test/consumers/token").count(),
            2,
            "{added}"
        );
        assert_eq!(
            added
                .matches("login.example.test/consumers/devicecode")
                .count(),
            2
        );
        assert!(!added.contains("organizations"));
        let held = declared(&path(), &added, &release).expect("it reads");
        let read = held.connections();
        let key = account("consumers")
            .shipped(&release)
            .expect("shipped")
            .key();
        let kept = read.get(&key).expect("the account is a connection");
        assert_eq!(
            kept.params().texts(),
            ["ada@example.test", "consumers"],
            "{added}"
        );
        for (twice, why) in [
            (account("consumers"), "the same account again"),
            (account("organizations"), "another choice of the same table"),
        ] {
            assert!(add(&path(), &added, &twice, &release).is_err(), "{why}");
        }
        assert!(add(&path(), BASE, &account("common"), &release).is_err());
        let removed = remove(&path(), &added, &account("consumers"), &release).expect("removed");
        assert_eq!(removed, BASE);
        // A table the release has since repinned still reads back with its option and goes.
        let repinned = added.replace(
            "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "sha256:2222222222222222222222222222222222222222222222222222222222222222",
        );
        assert_ne!(repinned, added);
        let held = declared(&path(), &repinned, &release).expect("it reads");
        assert_eq!(
            held.connections()
                .get(&key)
                .map(|kept| kept.params().texts()),
            Some(vec!["ada@example.test".to_owned(), "consumers".to_owned()])
        );
        let removed = remove(&path(), &repinned, &account("consumers"), &release).expect("removed");
        assert_eq!(removed, BASE);
    }

    /// A bundle whose setup is a plugin account with no choice: one grant that an authorization
    /// code gives, and the client the owner makes first.
    const GMAIL: &str = r#"
name = "gmail"
component = "gmail.wasm"
schema = "gmail.schema"

[setup]
group = "mail"
title = "a Gmail account"
origins = ["https://api.example.test"]
params = [{ name = "address", kind = "address" }]
steps = [
  { consent = "PLUGIN_GMAIL_ACCOUNT", label = "sign in", text = "Sign in.", purpose = ["read", "send"], parts = ["mail"], origin = "https://api.example.test", paths = ["/mail/v1/"], flow = { kind = "auth-code", authorize = "https://auth.example.test/authorize", token = "https://auth.example.test/token", client-id = "PLUGIN_GMAIL_CLIENT_ID", client-secret = "PLUGIN_GMAIL_CLIENT_SECRET", parts = [{ name = "mail", sentence = "its mail", scopes = ["https://api.example.test/mail"] }] } },
  { oauth-client = "PLUGIN_GMAIL_ACCOUNT", label = "its client", text = "Make it." },
]
"#;

    /// An account with no choice is written as a table and a roster entry too, takes one
    /// parameter, reads back by its address alone and leaves with its table.
    #[test]
    fn a_plugin_account_with_no_choice_writes_and_reads_back_by_its_address() {
        let release = release().or_shipping(Release::default().shipping(GMAIL));
        let account = Connection::parse("gmail", &["ada@example.test".to_owned()])
            .expect("an address is an account")
            .shipped(&release)
            .expect("shipped");
        let added = add(&path(), BASE, &account, &release).expect("added");
        assert!(added.contains("PLUGIN_GMAIL_ACCOUNT"), "{added}");
        assert!(added.contains("PLUGIN_GMAIL_CLIENT_ID"), "{added}");
        let held = declared(&path(), &added, &release).expect("it reads");
        let kept = held.connections();
        let kept = kept
            .get(&account.key())
            .expect("the account is a connection");
        assert_eq!(kept.params().texts(), ["ada@example.test"], "{added}");
        assert!(add(&path(), &added, &account, &release).is_err());
        let with_choice =
            Connection::parse("gmail", &["ada@example.test".to_owned(), "x".to_owned()])
                .expect("two texts read as a choice")
                .shipped(&release);
        assert!(with_choice.is_err());
        assert_eq!(
            remove(&path(), &added, &account, &release),
            Ok(BASE.to_owned())
        );
    }

    #[test]
    fn a_lieer_account_moves_onto_google_in_place() {
        let hers =
            Connection::parse("google", &["her@example.test".to_owned()]).expect("an account");
        let moved = add(&path(), BASE, &hers, &release()).expect("moved");
        assert_eq!(moved, BASE.replace("sync = \"gmail\"", "sync = \"google\""));
        assert_eq!(
            add(&path(), &moved, &hers, &release()),
            Err(EditError::Connection(Refused::Duplicate(hers.called())))
        );
    }

    #[test]
    fn removing_an_account_takes_its_table_only() {
        let hers =
            Connection::parse("lieer", &["her@example.test".to_owned()]).expect("an account");
        let removed = remove(&path(), BASE, &hers, &release()).expect("removed");
        let kept = BASE
            .split("\n# The first account")
            .next()
            .expect("the file before the account");
        assert!(removed.starts_with(kept), "{removed}");
        assert!(!removed.contains("her-at-example-test"), "{removed}");
        assert!(removed.contains("accounts = []"), "{removed}");
        assert!(
            declared(&path(), &removed, &release())
                .expect("it reads")
                .accounts
                .is_empty()
        );
    }
}
