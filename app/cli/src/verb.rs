//! The argument tree both binaries share, and the one `match` that runs it.

use std::path::Path;

use clap::Subcommand;

use crate::commands::{
    call, coding, context, decision, device, doctor, follow, heartbeat, init, instance, leaks,
    mail, mcp, migrate_ignores, migrate_objectives, migrate_plan_value, notify, plugin, prodrome,
    ran, release, secretary, secretspec, serve, situation, tap, todo, todos, typeset, up, vault,
    verify, weather,
};

/// Every verb the deployed binary answers.
#[derive(Debug, Subcommand)]
pub enum Verb {
    /// Report which capabilities this binary can perform, and what it reads this deployment to be.
    Doctor(doctor::Args),
    /// Write `instance.toml` from flags, prompting for what is missing at a terminal.
    Init(init::Args),
    /// One key of `instance.toml`, read or written by the parser the box reads it with.
    Instance(instance::Args),
    /// Serve the web app over the chain (private; writes need a named peer).
    Serve(serve::Args),
    /// Push a notice to the phone (a saved briefing, a conversation's brief, or `no-brief`
    /// when the brief failed); it carries no text.
    Notify(notify::Args),
    /// Serve the triage agent's tools over stdio (MCP); the capability bundle is the fence.
    Mcp,
    /// Author, read and record todos on the chain (trusted).
    Todo(todo::Args),
    /// Declare and set the situations of a store: facts with a level and no price.
    Situation(situation::Args),
    /// The one list of every store the deployment reads, most urgent first.
    Todos(todos::Args),
    /// Fetch the stores the deployment follows and never writes.
    Follow(follow::Args),
    /// Record, revise, withdraw, list and view the recorded decisions (designs and plans).
    Decision(decision::Args),
    /// Begin a todo store at a path, such as a project's roadmap, with no instance file.
    Prodrome(prodrome::Args),
    /// The version the project chain reads, and the release a train cuts from it.
    Release(release::Args),
    /// Who may write: the box's signing keys, and the device keys trusted or revoked.
    Device(device::Args),
    /// Pull every account, reindex, re-tag the inbox, and keep the report in the state directory.
    Sync,
    /// The triage queue: inbox mail not yet seen by hash, and not noise.
    New(mail::NewArgs),
    /// Whether this pass has anything for the model; exits 3 when nothing is new and all synced.
    Gate,
    /// Record how a triage pass ended, where the brief's alarm reads it.
    Heartbeat(heartbeat::Args),
    /// A model run's journal line: its counts and ids, never its words.
    Ran(ran::Args),
    /// Run any notmuch query, newest first.
    Search(mail::SearchArgs),
    /// A full message by notmuch id, or by canonical hash or a unique prefix of one.
    Show(mail::ShowArgs),
    /// Record a decision about a canonical message.
    Mark(mail::MarkArgs),
    /// Hash every message the index holds and record where each lives, so a hash cited before
    /// listings recorded hashes shows; reads every file once.
    LocateMail,
    /// Manage the wholesale-ignore list.
    Noise(mail::NoiseArgs),
    /// Send mail; human-only, since the agent's capability bundle has nothing that sends.
    Send(mail::SendArgs),
    /// Authorise an account with the device-code flow, or with no address set up this box.
    Auth(mail::AuthArgs),
    /// Long-running mail verbs: `idle` wakes triage on new mail ahead of the timer.
    Mail(mail::MailArgs),
    /// Encrypted state snapshot to Proton Drive (human-only).
    Vault(vault::Args),
    /// Enable the fetcher's services and run the doctor; refuses on a box not named in `<data>/FETCHER`.
    Up,
    /// Talk to the secretary: open a briefing conversation, list them, read one.
    Secretary(secretary::Args),
    /// Ask a route of the running server as the box's operator, signed with the root key: for
    /// testing the live box. A card that sends mail stays the owner's tap.
    Call(call::Args),
    /// Tap a card as the box's operator, through the route a device's tap takes; the box refuses
    /// every card that sends mail.
    Tap(tap::Args),
    /// One line of weather for the briefing, for `[persona]`'s city.
    Weather,
    /// Poll cloud coding sessions against their `claude/` branches; starting one is the app's tap.
    Coding(coding::Args),
    /// Run the `[[plugins]]` sources (a calendar's links) into the cache tier; the box's timer.
    Plugin(plugin::Args),
    /// How many tokens an agent reads to use and to develop each unit of the repository.
    Context(context::Args),
    /// The leak guard's matcher: each line of a tree to publish that names this deployment.
    Leaks(leaks::Args),
    /// Check the store: every object rehashed, every parent present, every head reachable.
    Verify(verify::Args),
    /// Add to each store's `.gitignore` the lines of its files local to this machine that it
    /// lacks (`/.writes`, since the Prodrome at 85e5083), as `verify` asks.
    MigrateIgnores(migrate_ignores::Args),
    /// Move a store's `objectives.toml` into the store as todos, once; prints the prices first.
    MigrateObjectives(migrate_objectives::Args),
    /// Print what the Prodrome's plan value, form C, changes in the instance's trees, as three
    /// counts; with `--write`, put each priority and deadline under its offset.
    MigratePlanValue(migrate_plan_value::Args),
    /// Print the file `secretspec set <NAME> --file` takes: every secret name this deployment
    /// may set, the code root's own and the ones its tables derive.
    Secretspec,
    /// Compile the text on stdin in the closed world (the child the box bounds in time).
    #[command(hide = true)]
    Typeset,
}

impl Verb {
    pub fn run(self, path: &Path) -> anyhow::Result<()> {
        match self {
            Verb::Doctor(args) => doctor::run(path, &args),
            Verb::Init(args) => init::run(path, args),
            Verb::Instance(args) => instance::run(path, &args),
            Verb::Serve(args) => serve::run(path, args),
            Verb::Notify(args) => notify::run(path, &args),
            Verb::Mcp => mcp::run(path),
            Verb::Todo(args) => todo::run(path, args),
            Verb::Situation(args) => situation::run(path, args),
            Verb::Todos(args) => todos::run(path, &args),
            Verb::Follow(args) => follow::run(path, &args),
            Verb::Decision(args) => decision::run(path, &args),
            Verb::Prodrome(args) => prodrome::run(path, &args),
            Verb::Release(args) => release::run(path, &args),
            Verb::Device(args) => device::run(path, &args),
            Verb::Sync => mail::sync(path),
            Verb::New(args) => mail::queue(path, &args),
            Verb::Gate => mail::gate(path),
            Verb::Heartbeat(args) => heartbeat::run(path, &args),
            Verb::Ran(args) => ran::run(path, &args),
            Verb::Search(args) => mail::search(path, &args),
            Verb::Show(args) => mail::show(path, &args),
            Verb::Mark(args) => mail::mark(path, &args),
            Verb::LocateMail => mail::locate_mail(path),
            Verb::Noise(args) => mail::noise(path, &args),
            Verb::Send(args) => mail::send(path, &args),
            Verb::Auth(args) => mail::auth(path, &args),
            Verb::Mail(args) => mail::mail_command(path, &args),
            Verb::Vault(args) => vault::run(path, &args),
            Verb::Up => up::run(path),
            Verb::Secretary(args) => secretary::run(path, &args),
            Verb::Call(args) => call::run(path, &args),
            Verb::Tap(args) => tap::run(path, &args),
            Verb::Weather => weather::run(path),
            Verb::Coding(args) => coding::run(path, &args),
            Verb::Plugin(args) => plugin::run(path, &args),
            Verb::Context(args) => context::run(&args),
            Verb::Leaks(args) => leaks::run(&args),
            Verb::Verify(args) => verify::run(path, &args),
            Verb::MigrateIgnores(args) => migrate_ignores::run(path, &args),
            Verb::MigrateObjectives(args) => migrate_objectives::run(path, &args),
            Verb::MigratePlanValue(args) => migrate_plan_value::run(path, &args),
            Verb::Secretspec => secretspec::run(path),
            Verb::Typeset => typeset::run(),
        }
    }
}

/// With `RUST_LOG` set, a subscriber with that filter, to stderr and plain since stdout is a
/// command's answer and the MCP server's protocol; `serve` and `mcp` install their own otherwise.
pub fn logs_when_asked() {
    if std::env::var_os("RUST_LOG").is_some() {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .with_writer(std::io::stderr)
            .with_ansi(false)
            .try_init();
    }
}

/// Under a unit (`JOURNAL_STREAM` set), the first read is one journal entry, said natively since a
/// pass captures stderr; a process a person runs says nothing, as its command line can hold words.
pub fn tell_the_journal(matches: &clap::ArgMatches) {
    if std::env::var_os("JOURNAL_STREAM").is_none() {
        return;
    }
    let verb = verb_of(matches);
    suzatary_lines::first_read::tell(move |what, spent| {
        let ms = spent.as_millis().to_string();
        let message = format!("{verb}: first read of the {what}, {ms} ms");
        let _ = crate::journal::say(&[
            ("MESSAGE", &message),
            ("SYSLOG_IDENTIFIER", "suzatary"),
            ("PRIORITY", "6"),
            ("SUZATARY_VERB", &verb),
            ("SUZATARY_READ", what),
            ("SUZATARY_MS", &ms),
        ]);
    });
}

/// The subcommands `matches` names, outermost first: names of the command tree, never an
/// argument's value (the tree takes no external subcommand).
fn verb_of(matches: &clap::ArgMatches) -> String {
    std::iter::successors(matches.subcommand(), |(_, inner)| inner.subcommand())
        .map(|(name, _)| name)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Print a failure and its causes under the program's name, and exit 1.
pub fn exit_on(program: &str, result: anyhow::Result<()>) {
    if let Err(failed) = result {
        for (depth, cause) in failed.chain().enumerate() {
            if depth == 0 {
                eprintln!("{program}: {cause}");
            } else {
                eprintln!("  {cause}");
            }
        }
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::Verb;

    #[derive(Debug, Parser)]
    struct Tree {
        #[command(subcommand)]
        verb: Verb,
    }

    /// An external subcommand's name would be the person's text.
    #[test]
    fn the_journal_names_the_verb_and_no_argument() {
        use clap::CommandFactory;
        fn each(command: &clap::Command) -> Vec<&clap::Command> {
            std::iter::once(command)
                .chain(command.get_subcommands().flat_map(each))
                .collect()
        }
        let tree = Tree::command();
        for command in each(&tree) {
            assert!(
                !command.is_allow_external_subcommands_set(),
                "{} takes an external subcommand",
                command.get_name()
            );
        }
        let matches = Tree::command().get_matches_from([
            "suzatary",
            "secretary",
            "dismiss",
            "2026-10-09-1",
            "3",
            "--reason",
            "Ada asked twice",
        ]);
        assert_eq!(super::verb_of(&matches), "secretary dismiss");
    }

    #[test]
    fn the_migrations_that_ran_are_no_verbs() {
        for argv in [
            &["secretary", "bound-answers"][..],
            &["secretary", "bound-answers", "--dry"],
            &["secretary", "carry-memory"],
            &["secretary", "carry-memory", "--check"],
            &["secretary", "migrate-inbox"],
            &["secretary", "migrate-inbox", "--dry"],
            &["secretary", "migrate-receipts"],
            &["secretary", "migrate-receipts", "--dry"],
            &["secretary", "migrate-models"],
            &["secretary", "migrate-models", "--dry"],
            &["secretary", "migrate-setup"],
            &["secretary", "migrate-setup", "--apply"],
            &["mail", "migrate-decisions"],
            &["mail", "migrate-decisions", "--dry"],
            &["mail", "migrate-health"],
            &["mail", "migrate-health", "--check"],
            &["plugin", "migrate-ledgers"],
            &["plugin", "migrate-ledgers", "--check"],
            &["plugin", "migrate"],
            &["sources", "migrate-health"],
        ] {
            let refused =
                Tree::try_parse_from(std::iter::once("suzatary").chain(argv.iter().copied()))
                    .expect_err("no such verb");
            assert_eq!(
                refused.kind(),
                clap::error::ErrorKind::InvalidSubcommand,
                "{argv:?}: {refused}"
            );
        }
    }
}
