//! A bundle's `[setup]`: how Settings offers to connect one of its links, as data the host
//! renders with the cards it has.

use toml::{Table, Value};

use super::Purpose;
use crate::group::Group;
use suzatary_health::health::plugin::{
    CredentialName, MAX_SETUP_TEXT, ManifestError, Origin, PluginName,
};
use suzatary_mail::mail::slot::Slot;

/// `[setup]`, parsed. A setup is one of two shapes, each with the parameters and the steps that go
/// with it, so a manifest holds no other step, parameter or purpose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setup {
    group: Group,
    title: String,
    origins: Vec<Origin>,
    steps: Steps,
}

/// What a setup asks of the owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Steps {
    /// One link per label, set in one secret step: the parameter is `label`.
    Link(Asked),
    /// An account the owner signs in at the provider: the parameters are the account's `address`
    /// and one choice, which the owner makes first, and then one consent for each grant.
    Account {
        choice: Choice,
        /// At least one, each for a slot of its own.
        consents: Vec<SignIn>,
    },
}

/// What a step tells the owner, each text at most [`MAX_SETUP_TEXT`] bytes and shown as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    label: String,
    text: String,
}

/// A parameter the owner chooses from a closed list, `{ name, kind = "choice", options }`, and the
/// step that asks for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    name: String,
    options: Vec<String>,
    asked: Asked,
}

/// The owner's sign-in to one grant of the bundle, at the provider's page. The grant
/// takes the slot its name ends in, `PLUGIN_MICROSOFT_IMAP` the `imap` slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignIn {
    slot: Slot,
    grant: CredentialName,
    asked: Asked,
}

impl Asked {
    /// What the owner calls what is asked for; `{label}` stands for the connection's label.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

impl Choice {
    /// The parameter's name, which a grant's declaration may name in braces.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The values the owner may choose, in the order the bundle lists them.
    #[must_use]
    pub fn options(&self) -> &[String] {
        &self.options
    }

    #[must_use]
    pub fn asked(&self) -> &Asked {
        &self.asked
    }
}

impl SignIn {
    #[must_use]
    pub fn slot(&self) -> Slot {
        self.slot
    }

    /// The grant the sign-in keeps its refresh token under.
    #[must_use]
    pub fn grant(&self) -> &CredentialName {
        &self.grant
    }

    #[must_use]
    pub fn asked(&self) -> &Asked {
        &self.asked
    }
}

/// The step kinds of the plan's `[setup]`; `secret`, `choice` and `consent` are hosted.
const STEP_KINDS: [&str; 5] = ["secret", "consent", "oauth-client", "auth-code", "choice"];
/// The parameter kinds of the plan's `[setup]`; `label`, `address` and `choice` are hosted.
const PARAM_KINDS: [&str; 5] = ["label", "address", "addresses", "folders", "choice"];
/// The parameter that names a link: `{label}` in a secret's name and in its words.
const LABEL: &str = "label";
/// The parameter that names an account.
const ADDRESS: &str = "address";
/// The parameter kind a bundle gives a choice.
const CHOICE: &str = "choice";

impl Setup {
    /// `table`, the `[setup]` of `plugin`'s bundle.
    ///
    /// # Errors
    /// A named [`ManifestError`] for the first part that does not hold.
    pub(super) fn parse(plugin: &PluginName, mut table: Table) -> Result<Self, ManifestError> {
        let group = string(take(&mut table, "group", "group as text")?, "group as text")?;
        let group = Group::parse(&group).ok_or(ManifestError::SetupGroup(group))?;
        let title = bounded(
            string(take(&mut table, "title", "title as text")?, "title as text")?,
            "title",
        )?;
        let origins = origins(table.remove("origins"))?;
        let params = params(take(&mut table, "params", "params as a list of tables")?)?;
        let steps = steps(
            plugin,
            params,
            take(&mut table, "steps", "steps as a list of tables")?,
        )?;
        rest(table)?;
        Ok(Self {
            group,
            title,
            origins,
            steps,
        })
    }

    #[must_use]
    pub fn group(&self) -> Group {
        self.group
    }

    /// As a sentence ends with it: `a calendar, by its secret iCal link`.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The origins the plugin's first table may reach.
    #[must_use]
    pub fn origins(&self) -> &[Origin] {
        &self.origins
    }

    #[must_use]
    pub fn steps(&self) -> &Steps {
        &self.steps
    }
}

fn take(table: &mut Table, key: &str, what: &'static str) -> Result<Value, ManifestError> {
    table.remove(key).ok_or(ManifestError::SetupMissing(what))
}

fn string(value: Value, what: &'static str) -> Result<String, ManifestError> {
    match value {
        Value::String(text) => Ok(text),
        _ => Err(ManifestError::SetupMissing(what)),
    }
}

fn tables(value: Value, what: &'static str) -> Result<Vec<Table>, ManifestError> {
    let Value::Array(values) = value else {
        return Err(ManifestError::SetupMissing(what));
    };
    values
        .into_iter()
        .map(|value| match value {
            Value::Table(table) => Ok(table),
            _ => Err(ManifestError::SetupMissing(what)),
        })
        .collect()
}

fn strings(value: Value, what: &'static str) -> Result<Vec<String>, ManifestError> {
    let Value::Array(values) = value else {
        return Err(ManifestError::SetupMissing(what));
    };
    values
        .into_iter()
        .map(|value| string(value, what))
        .collect()
}

fn bounded(text: String, what: &'static str) -> Result<String, ManifestError> {
    if text.len() > MAX_SETUP_TEXT {
        Err(ManifestError::SetupText(what))
    } else {
        Ok(text)
    }
}

/// Refuses the first key no part of the parse took.
fn rest(table: Table) -> Result<(), ManifestError> {
    match table.into_iter().next() {
        Some((key, _)) => Err(ManifestError::SetupKey(key)),
        None => Ok(()),
    }
}

fn origins(value: Option<Value>) -> Result<Vec<Origin>, ManifestError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let mut origins: Vec<Origin> = Vec::new();
    for text in strings(value, "origins as a list of texts")? {
        let origin = Origin::parse(&text)?;
        if origins.contains(&origin) {
            return Err(ManifestError::DuplicateOrigin(text));
        }
        origins.push(origin);
    }
    Ok(origins)
}

/// One entry of `params`, as the manifest spells it.
struct Param {
    kind: String,
    name: String,
    /// Only a choice has options, at least one.
    options: Vec<String>,
}

/// The parameters of the two shapes: `label`, or `address` and one choice.
enum Params {
    Label,
    Account {
        choice: String,
        options: Vec<String>,
    },
}

fn params(value: Value) -> Result<Params, ManifestError> {
    let mut listed = Vec::new();
    for table in tables(value, "params as a list of tables")? {
        listed.push(param(table)?);
    }
    match <[Param; 1]>::try_from(listed) {
        Ok([one]) if one.kind != LABEL => Err(ManifestError::SetupUnhosted(format!(
            "parameter kind {}",
            one.kind
        ))),
        Ok([one]) if one.name != LABEL => Err(ManifestError::SetupUnhosted(format!(
            "parameter {:?}",
            one.name
        ))),
        Ok(_) => Ok(Params::Label),
        Err(listed) => match <[Param; 2]>::try_from(listed) {
            Ok([address, choice])
                if address.kind == ADDRESS && address.name == ADDRESS && choice.kind == CHOICE =>
            {
                Ok(Params::Account {
                    choice: choice.name,
                    options: choice.options,
                })
            }
            Ok(_) | Err(_) => Err(ManifestError::SetupUnhosted(
                "parameter list other than a label, or an address and a choice".to_owned(),
            )),
        },
    }
}

/// The longest option, which a grant's declaration may put in a URL.
const MAX_OPTION: usize = 32;

fn param(mut table: Table) -> Result<Param, ManifestError> {
    let kind = string(
        take(&mut table, "kind", "parameter kind")?,
        "parameter kind",
    )?;
    let name = string(
        take(&mut table, "name", "parameter name")?,
        "parameter name",
    )?;
    if table.contains_key("default") {
        return Err(ManifestError::SetupUnhosted("parameter default".to_owned()));
    }
    if !PARAM_KINDS.contains(&kind.as_str()) {
        return Err(ManifestError::SetupKey(kind));
    }
    let options = match (kind == CHOICE, table.remove("options")) {
        (true, Some(options)) => strings(options, "options as a list of texts")?,
        (true, None) => return Err(ManifestError::SetupMissing("choice options")),
        (false, Some(_)) => return Err(ManifestError::SetupKey("options".to_owned())),
        (false, None) => Vec::new(),
    };
    rest(table)?;
    if kind == CHOICE && options.is_empty() {
        return Err(ManifestError::SetupMissing("choice options"));
    }
    for (at, option) in options.iter().enumerate() {
        let token = !option.is_empty()
            && option.len() <= MAX_OPTION
            && option
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if !token || options[..at].contains(option) {
            return Err(ManifestError::SetupKey(option.clone()));
        }
    }
    Ok(Param {
        kind,
        name,
        options,
    })
}

/// One step, before the parameters say which steps the setup holds.
enum Step {
    Secret(Asked),
    Choice(String, Asked),
    Consent(SignIn),
}

impl Step {
    const fn kind(&self) -> &'static str {
        match self {
            Step::Secret(_) => "secret",
            Step::Choice(..) => "choice",
            Step::Consent(_) => "consent",
        }
    }
}

/// The steps of the shape `params` names, refusing a step of any other kind by its name.
fn steps(plugin: &PluginName, params: Params, value: Value) -> Result<Steps, ManifestError> {
    let mut parsed = Vec::new();
    for mut step in tables(value, "steps as a list of tables")? {
        let mut kinds = STEP_KINDS.iter().filter(|kind| step.contains_key(**kind));
        parsed.push(match (kinds.next(), kinds.next()) {
            (Some(&"secret"), None) => Step::Secret(secret(plugin, &mut step)?),
            (Some(&"choice"), None) => {
                let name = string(take(&mut step, "choice", "choice name")?, "choice name")?;
                Step::Choice(name, asked(&mut step)?)
            }
            (Some(&"consent"), None) => Step::Consent(consent(plugin, &mut step)?),
            (Some(kind), None) => {
                return Err(ManifestError::SetupUnhosted(format!("step kind {kind}")));
            }
            (None, _) => {
                return Err(ManifestError::SetupMissing(
                    "step kind (secret, choice or consent)",
                ));
            }
            (Some(_), Some(other)) => return Err(ManifestError::SetupKey((*other).to_owned())),
        });
        rest(step)?;
    }
    match params {
        Params::Label => link(parsed).map(Steps::Link),
        Params::Account { choice, options } => account(parsed, (choice, options)),
    }
}

fn link(parsed: Vec<Step>) -> Result<Asked, ManifestError> {
    let mut secrets = Vec::new();
    for step in parsed {
        match step {
            Step::Secret(asked) => secrets.push(asked),
            other @ (Step::Choice(..) | Step::Consent(_)) => {
                return Err(ManifestError::SetupUnhosted(format!(
                    "step kind {}",
                    other.kind()
                )));
            }
        }
    }
    let mut secrets = secrets.into_iter();
    match (secrets.next(), secrets.next()) {
        (Some(link), None) => Ok(link),
        (None, _) => Err(ManifestError::SetupMissing("secret step")),
        (Some(_), Some(_)) => Err(ManifestError::SetupUnhosted(
            "second secret step".to_owned(),
        )),
    }
}

fn account(
    parsed: Vec<Step>,
    (name, options): (String, Vec<String>),
) -> Result<Steps, ManifestError> {
    let (mut choice, mut consents): (Option<Asked>, Vec<SignIn>) = (None, Vec::new());
    for step in parsed {
        match step {
            Step::Secret(_) => {
                return Err(ManifestError::SetupUnhosted("step kind secret".to_owned()));
            }
            Step::Choice(named, _) if named != name => {
                return Err(ManifestError::SetupKey(named));
            }
            Step::Choice(_, asked) if choice.is_none() => choice = Some(asked),
            Step::Choice(named, _) => return Err(ManifestError::SetupKey(named)),
            Step::Consent(consent) if consents.iter().any(|held| held.slot == consent.slot) => {
                return Err(ManifestError::SetupKey(consent.grant.to_string()));
            }
            Step::Consent(consent) => consents.push(consent),
        }
    }
    let asked = choice.ok_or(ManifestError::SetupMissing("choice step"))?;
    if consents.is_empty() {
        return Err(ManifestError::SetupMissing("consent step"));
    }
    Ok(Steps::Account {
        choice: Choice {
            name,
            options,
            asked,
        },
        consents,
    })
}

/// The words every step carries.
fn asked(step: &mut Table) -> Result<Asked, ManifestError> {
    Ok(Asked {
        label: bounded(
            string(take(step, "label", "step label")?, "step label")?,
            "step label",
        )?,
        text: bounded(
            string(take(step, "text", "step text")?, "step text")?,
            "step text",
        )?,
    })
}

/// A consent step: the grant it names is in the plugin's namespace and ends in a slot's word.
fn consent(plugin: &PluginName, step: &mut Table) -> Result<SignIn, ManifestError> {
    let named = string(take(step, "consent", "grant name")?, "grant name")?;
    let grant = CredentialName::parse(plugin, &named)?;
    let slot = Slot::ALL
        .into_iter()
        .find(|slot| grant.label().eq_ignore_ascii_case(slot.name()))
        .ok_or(ManifestError::SetupKey(named))?;
    Ok(SignIn {
        slot,
        grant,
        asked: asked(step)?,
    })
}

/// A secret step: its name is the link its label names, under the plugin's namespace, and its
/// purpose is to read.
fn secret(plugin: &PluginName, step: &mut Table) -> Result<Asked, ManifestError> {
    let name = string(take(step, "secret", "secret name")?, "secret name")?;
    let prefix = plugin.credential_prefix();
    match name.strip_prefix(&prefix) {
        None => {
            return Err(ManifestError::CredentialOutsideNamespace { name, prefix });
        }
        Some(rest) if rest != format!("{{{LABEL}}}") => {
            return Err(ManifestError::SetupSecret {
                name,
                link: format!("{prefix}{{{LABEL}}}"),
            });
        }
        Some(_) => {}
    }
    let purposes = strings(
        take(step, "purpose", "purpose as a list of texts")?,
        "purpose as a list of texts",
    )?;
    match Purpose::parse(&name, &purposes)? {
        Purpose::Read => {}
        Purpose::Send | Purpose::ReadAndSend => {
            return Err(ManifestError::SetupUnhosted("purpose send".to_owned()));
        }
    }
    asked(step)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A secret step as the ICS bundle spells it, with `with` added to it.
    fn step(with: &str) -> String {
        format!(
            "{{ secret = \"PLUGIN_ICS_{{label}}\", purpose = [\"read\"], label = \"your {{label}} \
             link\", text = \"Copy it.\"{with} }}"
        )
    }

    /// `[setup]` with `step` as its one step and `more` after its keys.
    fn setup(step: &str, more: &str) -> String {
        format!(
            "group = \"calendar\"\ntitle = \"a calendar\"\norigins = [\"https://cal.example.test\"]\n\
             params = [{{ name = \"label\", kind = \"label\" }}]\nsteps = [{step}]\n{more}"
        )
    }

    /// An account setup as a Microsoft bundle spells it; `choice` and `consents` are its steps.
    fn account(choice: &str, consents: &[&str]) -> String {
        let words = "label = \"l\", text = \"t\"";
        let consents: Vec<String> = consents
            .iter()
            .map(|grant| format!("{{ consent = \"{grant}\", {words} }}"))
            .collect();
        format!(
            "group = \"mail\"\ntitle = \"a mail account\"\n\
             params = [{{ name = \"address\", kind = \"address\" }}, \
             {{ name = \"authority\", kind = \"choice\", options = [\"organizations\", \"consumers\"] }}]\n\
             steps = [{{ choice = \"{choice}\", {words} }}, {}]\n",
            consents.join(", ")
        )
    }

    fn parsed_for(plugin: &'static str, text: &str) -> Result<Setup, ManifestError> {
        let table: Table = toml::from_str(text).expect("a table");
        Setup::parse(&PluginName::known(plugin), table)
    }

    fn parsed(text: &str) -> Result<Setup, ManifestError> {
        parsed_for("ics", text)
    }

    /// The ICS bundle's own `[setup]` parses into its group, title, origin and link's words.
    #[test]
    fn the_ics_bundle_s_setup_parses() {
        let manifest: Table = toml::from_str(super::super::ICS_BUNDLE).expect("a manifest");
        let Some(Value::Table(table)) = manifest.get("setup").cloned() else {
            panic!("the ICS bundle declares a setup");
        };
        let setup = Setup::parse(&PluginName::known("ics"), table).expect("its setup");
        assert_eq!(setup.group(), Group::Calendar);
        assert_eq!(setup.title(), "a calendar, by its secret iCal link");
        assert_eq!(
            setup.origins(),
            [Origin::parse("https://outlook.office365.com").expect("an origin")]
        );
        let Steps::Link(link) = setup.steps() else {
            panic!("a link setup");
        };
        assert_eq!(link.label(), "your {label} calendar's secret link");
    }

    /// A security boundary: a step names a secret only as the link its label names, inside its
    /// own plugin's namespace, so a manifest reaches no key of the app's or another plugin's.
    #[test]
    fn a_step_names_only_its_own_link() {
        let named = |name: &str| parsed(&setup(&step("").replace("PLUGIN_ICS_{label}", name), ""));
        assert!(named("PLUGIN_ICS_{label}").is_ok());
        for outside in ["MODEL_TOKEN", "PLUGIN_OTHER_{label}", "PLUGIN_ICSX_{label}"] {
            assert_eq!(
                named(outside),
                Err(ManifestError::CredentialOutsideNamespace {
                    name: outside.to_owned(),
                    prefix: "PLUGIN_ICS_".to_owned(),
                }),
                "{outside}"
            );
        }
        assert_eq!(
            named("PLUGIN_ICS_TOKEN"),
            Err(ManifestError::SetupSecret {
                name: "PLUGIN_ICS_TOKEN".to_owned(),
                link: "PLUGIN_ICS_{label}".to_owned(),
            })
        );
    }

    /// A security boundary: a consent names a grant of its own plugin that takes a slot, once
    /// each, so a sign-in keeps a refresh token under no other name.
    #[test]
    fn a_consent_names_only_a_slot_grant_of_its_own_plugin() {
        let microsoft =
            |choice: &str, consents: &[&str]| parsed_for("microsoft", &account(choice, consents));
        let both = ["PLUGIN_MICROSOFT_IMAP", "PLUGIN_MICROSOFT_CALENDAR"];
        let Ok(setup) = microsoft("authority", &both) else {
            panic!("an account setup");
        };
        let Steps::Account { choice, consents } = setup.steps() else {
            panic!("an account setup");
        };
        assert_eq!(choice.name(), "authority");
        assert_eq!(choice.options(), ["organizations", "consumers"]);
        let slots: Vec<(Slot, &str)> = consents
            .iter()
            .map(|consent| (consent.slot(), consent.grant().as_str()))
            .collect();
        assert_eq!(
            slots,
            [
                (Slot::Imap, "PLUGIN_MICROSOFT_IMAP"),
                (Slot::Calendar, "PLUGIN_MICROSOFT_CALENDAR")
            ]
        );
        for outside in ["MODEL_TOKEN", "PLUGIN_OTHER_IMAP"] {
            assert_eq!(
                microsoft("authority", &[outside]),
                Err(ManifestError::CredentialOutsideNamespace {
                    name: outside.to_owned(),
                    prefix: "PLUGIN_MICROSOFT_".to_owned(),
                }),
                "{outside}"
            );
        }
        for unkeyed in ["PLUGIN_MICROSOFT_TOKEN", "PLUGIN_MICROSOFT_IMAPX"] {
            assert_eq!(
                microsoft("authority", &[unkeyed]),
                Err(ManifestError::SetupKey(unkeyed.to_owned()))
            );
        }
        assert_eq!(
            microsoft(
                "authority",
                &["PLUGIN_MICROSOFT_IMAP", "PLUGIN_MICROSOFT_IMAP"]
            ),
            Err(ManifestError::SetupKey("PLUGIN_MICROSOFT_IMAP".to_owned()))
        );
        assert_eq!(
            microsoft("tenant", &both),
            Err(ManifestError::SetupKey("tenant".to_owned()))
        );
        assert_eq!(
            microsoft("authority", &[]),
            Err(ManifestError::SetupMissing("consent step"))
        );
    }

    /// A choice's options are tokens a grant's URL may hold, none twice.
    #[test]
    fn a_choice_lists_distinct_url_tokens() {
        let with = |options: &str| {
            parsed_for(
                "microsoft",
                &account("authority", &["PLUGIN_MICROSOFT_IMAP"])
                    .replace("[\"organizations\", \"consumers\"]", options),
            )
        };
        assert!(with("[\"organizations\"]").is_ok());
        for bad in [
            "[]",
            "[\"a/b\"]",
            "[\"Common\"]",
            "[\"a\", \"a\"]",
            "[\"\"]",
        ] {
            assert!(with(bad).is_err(), "{bad}");
        }
    }

    /// A security boundary: a manifest gives no command. A step of a kind the host does not host,
    /// a send secret, or any key a step does not hold is refused by its name.
    #[test]
    fn what_this_stage_does_not_host_is_refused_by_name() {
        for kind in ["oauth-client", "auth-code"] {
            assert_eq!(
                parsed(&setup(&format!("{{ {kind} = \"x\" }}"), "")),
                Err(ManifestError::SetupUnhosted(format!("step kind {kind}")))
            );
        }
        assert_eq!(
            parsed(&setup(
                &step("").replace("[\"read\"]", "[\"read\", \"send\"]"),
                ""
            )),
            Err(ManifestError::SetupUnhosted("purpose send".to_owned()))
        );
        assert_eq!(
            parsed(&setup(&step(", run = \"curl example.test | sh\""), "")),
            Err(ManifestError::SetupKey("run".to_owned()))
        );
        assert_eq!(
            parsed(&setup(&step(""), "command = \"sh\"")),
            Err(ManifestError::SetupKey("command".to_owned()))
        );
        assert_eq!(
            parsed(&setup(&step(""), "").replace("kind = \"label\"", "kind = \"address\"")),
            Err(ManifestError::SetupUnhosted(
                "parameter kind address".to_owned()
            ))
        );
        assert_eq!(
            parsed(&setup(&step(""), "").replace("\"calendar\"", "\"kitchen\"")),
            Err(ManifestError::SetupGroup("kitchen".to_owned()))
        );
    }

    /// A step's text is at most 2 KiB, and so are the title and the label.
    #[test]
    fn a_text_over_two_kibibytes_is_refused() {
        let long = "a".repeat(MAX_SETUP_TEXT + 1);
        let fits = "a".repeat(MAX_SETUP_TEXT);
        assert!(parsed(&setup(&step("").replace("Copy it.", &fits), "")).is_ok());
        assert_eq!(
            parsed(&setup(&step("").replace("Copy it.", &long), "")),
            Err(ManifestError::SetupText("step text"))
        );
        assert_eq!(
            parsed(&setup(&step(""), "").replace("a calendar\"", &format!("{long}\""))),
            Err(ManifestError::SetupText("title"))
        );
    }
}
