//! The merge gate's steps and the lists they name. A step runs in its half's lane, after the steps
//! before it in that lane; the lanes of a half run side by side, and `quiet` runs last, alone.

use super::{
    Beside, Command, Half, Lane, Part, Paths, Reads, Scripts, Shared, Step, TestDir, Units,
    WebOutput,
};

/// Files every Rust and web unit skips unless `CRATE_READS` declares one for it.
pub const CLI_ONLY: &[&str] = &[
    "CHANGELOG.md",
    "changelog.d",
    "CLAUDE.md",
    "app/release.toml",
];
#[rustfmt::skip]
pub(crate) const RUST_BASE: &[&str] = &["web/src", "web/test", "web/e2e", "web/typst", "android", "docs", "memory"];
const UNREAD: &[&str] = &["android", "docs", "memory"];
#[rustfmt::skip]
const WEB_APP_SKIPS: &[&str] = &[
    "app/cli/src", "app/cli/tests", "app/io-access/src", "app/io-local/src", "app/io-typeset/src",
    "app/io-chains/src", "app/io-model/src", "app/io-mail/src", "app/io-sources/src", "app/os/src",
    "app/plugin/src", "app/plugin/tests", "app/plugin-fence/src", "app/plugin-fence/wit",
    "app/plugin-fence/wit-old", "app/plugin-fence/wit-previous", "app/plugin-ics/src",
    "app/plugin-ics/tests", "app/server/src", "app/tooling/src", "app/tooling/tests",
    "app/wit/plugin.wit", "app/wit/v0.4/plugin.wit", "app/wit/v0.5/plugin.wit",
    "app/wit/v0.6/plugin.wit", "app/wit/v0.7/plugin.wit", "app/wit/actor.wit",
];

pub(crate) const RUST: Paths = Paths::AllBut(&[Part::Listed(RUST_BASE), Part::Listed(CLI_ONLY)]);
#[rustfmt::skip]
pub(crate) const WEB: Paths = Paths::AllBut(&[Part::Listed(UNREAD), Part::Listed(CLI_ONLY), Part::Listed(WEB_APP_SKIPS)]);
/// build-web and nix-web read `web/`, the scripts they run and the flake; the Rust of `app` reaches
/// them only as web-inputs' outputs, by content. `suzatary-web`'s fileset holds nothing else.
const WEB_BUNDLE: Paths = Paths::Only(&[Part::Listed(&["web"])]);
/// The members the script guards build: their own, the testkit and the train's tool.
pub(crate) const SCRIPT_GUARDS_MEMBERS: &[&str] = &["script-guards", "testkit", "tooling"];
#[rustfmt::skip]
const SCRIPT_GUARDS: Paths = Paths::AllBut(&[Part::Listed(RUST_BASE), Part::Listed(CLI_ONLY), Part::OtherMembers]);
#[rustfmt::skip]
const PUBLIC: Paths = Paths::AllBut(&[Part::PrivateHistory, Part::Listed(&["docs", "memory", "android"])]);
const WEB_LIVE: Paths = Paths::AllBut(&[Part::Listed(UNREAD), Part::Listed(CLI_ONLY)]);

/// The `all` modules that find the owner's data tree through `instance::ENV`.
pub const LIVE_MODULES: &[&str] = &[
    "accounts",
    "context_headroom",
    "live_blocks",
    "perf_fold_chain",
];
/// What the pins' verb and the live modules read of the tree, beside `LIVE_MODULES`' files.
#[rustfmt::skip]
const LIVE_READS: &[&str] = &[
    "CLAUDE.md", "app/Cargo.toml", "app/Cargo.lock", "app/wit", "app/address", "app/base",
    "app/record", "app/release", "app/store", "app/skeleton", "app/signatures", "app/todo",
    "app/plan", "app/held", "app/memory", "app/mail", "app/health", "app/triage", "app/services",
    "app/grant", "app/google", "app/connect", "app/inbox", "app/conversations", "app/lines",
    "app/topics", "app/digest", "app/stores", "app/cards", "app/secretary", "app/api",
    "app/server", "app/os", "app/io-access", "app/io-local", "app/io-typeset", "app/io-chains",
    "app/io-model", "app/io-mail", "app/io-sources", "app/plugin", "app/plugin-ics/Cargo.toml",
    "app/plugin-ics/plugin.toml", "app/plugin-fence/Cargo.toml", "app/wasm/Cargo.toml",
    "app/cli/Cargo.toml", "app/cli/src", "app/cli/tests/common", "app/cli/tests/this_box.rs",
    "app/cli/tests/all.rs", "app/testkit", "app/script-guards/Cargo.toml", "app/pages",
    "app/tooling", "tokens.typ", "web/static/tokens.css", "web/static/style.css",
];
const LIVE: Paths = Paths::Only(&[Part::Listed(LIVE_READS), Part::LiveModules]);

/// The guards whose verdict the public tree cannot give, which the live half runs on the box:
/// they read this deployment, the box's shell, a path the projection writes otherwise, or this
/// checkout's history. `merge_gate.rs` reads the guards' sources to this list.
pub const BOX_GUARDS: &[&str] = &[
    "commit_msg_wiring_this_clone_runs_the_hook",
    "gate_runs::merge_gate_public_tree_skips_only_the_private_history",
    "leak::personal_terms_no_tracked_file_names_a_person",
    "leak::public_tree_holds_nothing_of_this_deployment",
    "leak::public_tree_is_a_fixpoint_of_itself",
    "merge_gate::merge_gate_live_guards_are_the_guards_that_read_beyond_the_public_tree",
    "the_data_push_stages_only_files_it_accepts",
    "the_data_repository_tracks_nothing_of_the_box_local_tier",
];

/// The unit tests that read the live chain, and the scenes the live half runs over a copy of the
/// data tree.
pub const LIVE_WEB_UNITS: &[&str] = &["web/test/wasm.test.ts"];
pub(crate) const LIVE_SCENES: &[&str] = &["pages"];

/// The scripts every step reads: the gate's own and what it sources.
pub const GATE_SCRIPTS: &[&str] = &["merge-gate.sh", "background.sh", "nix-out.sh"];
/// What flake.nix and nix/ build the Nix outputs from.
#[rustfmt::skip]
const NIX: &[&str] = &[
    "app-builds.sh", "build-web.sh", "followed.sh", "secret-rules.toml", "sign-apk.sh",
    "typst-packages.mjs", "wasm-ceiling.sh", "web-inputs.sh", "web-static.sh", "wire.sh",
];
const NIX_RUNS: Scripts = Scripts::Runs(&[NIX]);

/// Paths a member's tests read beyond its cargo dependencies, as (package, path).
pub const CRATE_READS: &[(&str, &str)] = &[
    ("suzatary", "app"),
    ("suzatary", "CLAUDE.md"),
    ("suzatary-services", "app/plugin-ics/plugin.toml"),
    ("suzatary-io-local", "CLAUDE.md"),
    ("suzatary-io-typeset", "app/api/tests/web"),
    ("suzatary-wasm", "app/io-chains/tests/fixtures/written-0.11"),
    ("suzatary-plugin", "app/io-mail/tests/fixtures"),
    ("suzatary-tooling", "app/release.toml"),
    ("suzatary-tooling", "CHANGELOG.md"),
];

/// Where a test file's imports can lead.
pub(crate) const UNIT_SCOPES: &[&str] = &["web/src", "web/test", "web/e2e"];

/// What a directory's units read with no import naming it.
#[must_use]
pub const fn shared(dir: TestDir) -> &'static [Shared] {
    match dir {
        TestDir::Test => &[
            Shared::Every("web/src/view/tokens.ts"),
            Shared::One("web/test/e2estores.test.ts", "web/e2e"),
            // The bundle law builds the page's and the worker's bundles from web/src.
            Shared::One("web/test/bundle.test.ts", "web/src"),
            Shared::One("web/test/framework.test.ts", "web/src"),
            Shared::One("web/test/stored14.test.ts", "web/test/v14"),
            Shared::Every("app/api/tests/web"),
            Shared::Every("app/io-chains/tests/fixtures"),
        ],
        TestDir::E2e => &[
            Shared::Every("web/src"),
            Shared::Every("web/e2e/typstbench.ts"),
            Shared::One("web/e2e/painter.test.ts", "web/e2e/painterlaws.ts"),
            Shared::One("web/e2e/toy.test.ts", "web/e2e/toyapp.ts"),
        ],
    }
}

/// The step that makes web-inputs' outputs.
pub(crate) const OUTPUTS_MAKER: &str = "web-inputs";

#[rustfmt::skip]
const WIRE_TS: WebOutput = WebOutput::new("SUZATARY_WIRE_TS", "suzatary-web-ts", "web/src/wire/generated");
#[rustfmt::skip]
const CONFORMANCE: WebOutput = WebOutput::new("SUZATARY_PRODROME_CONFORMANCE", "suzatary-vector-json", "web/modules/vectors");
#[rustfmt::skip]
const PRODROME_WASM: WebOutput = WebOutput::new("SUZATARY_PRODROME_WASM", "suzatary-wasm", "web/modules/prodrome")
    .developed("suzatary-wasm-dev");
#[rustfmt::skip]
const VIEWS_WASM: WebOutput = WebOutput::new("SUZATARY_VIEWS_WASM", "suzatary-views-wasm", "web/modules/views")
    .developed("suzatary-views-wasm-dev");
#[rustfmt::skip]
const TYPESET_WASM: WebOutput = WebOutput::new("SUZATARY_TYPESET_WASM", "suzatary-typeset-wasm", "web/modules/typeset");
#[rustfmt::skip]
const FRAMEWORK_WEB: WebOutput = WebOutput::new("SUZATARY_FRAMEWORK_WEB", "suzatary-framework-web", "web/src/prosopon");

/// web-inputs' outputs. The two wasm modules have a build of their own in development.
#[rustfmt::skip]
pub(crate) const WEB_OUTPUTS: &[WebOutput] = &[WIRE_TS, CONFORMANCE, PRODROME_WASM, VIEWS_WASM, TYPESET_WASM, FRAMEWORK_WEB];

/// The outputs a unit may load: it reads an output's entry when its files name the variable.
pub(crate) const fn loads(dir: TestDir) -> &'static [WebOutput] {
    match dir {
        TestDir::Test => &[PRODROME_WASM, VIEWS_WASM, TYPESET_WASM, CONFORMANCE],
        TestDir::E2e => &[CONFORMANCE],
    }
}
/// Every page loads the prodrome and typeset modules as it starts; the views module, when it runs a
/// page.
pub(crate) const SCENE_LATER: &[WebOutput] = &[VIEWS_WASM];

/// The app's outputs gate.yml's `build-app` job builds once per tree.
pub(crate) const APP_BUILD: &[&str] = &["suzatary", "suzatary-plugins"];

/// Steps kept and run together: one writes what another reads outside the tree.
pub const TOGETHER: &[&[&str]] = &[&["fence-plugin", "plugin-fence", "plugin-sync"]];

/// The heavy steps, in the order they take the machine: the one with the most work behind it in its
/// lane first. Two builds side by side ran the box (11 GB) out of memory.
#[rustfmt::skip]
pub const HEAVY: &[&str] = &[
    "build", "web-inputs", "public-tree", "clippy", "clippy-fixture", "doc", "deploy-build",
];

/// The steps whose red ends their half: the run's other steps do not start, and the running ones
/// stop (a nightly runs every step all the same).
pub const STOPS: &[&str] = &["public-check"];

const NOTHING: &[Beside] = &[];
const RUNNERS: &[Beside] = &[Beside::Runners];
const STORES: &[Beside] = &[Beside::Stores];

const fn tree(
    lane: Lane,
    name: &'static str,
    reads: Reads,
    beside: &'static [Beside],
    words: &'static [&'static str],
) -> Step {
    live(lane, name, reads, beside, Command::Words(words)).half(Half::Tree)
}

const fn live(
    lane: Lane,
    name: &'static str,
    reads: Reads,
    beside: &'static [Beside],
    command: Command,
) -> Step {
    Step {
        half: Half::Live,
        name,
        lane,
        reads,
        beside,
        scripts: Scripts::Every,
        command,
    }
}

/// Every step, in the order each lane runs its own.
#[rustfmt::skip]
pub const STEPS: &[Step] = &[
    tree(Lane::Check, "fmt", Reads::Paths(RUST), NOTHING, &["cargo", "fmt", "--manifest-path", "app/Cargo.toml", "--all", "--check"]),
    tree(Lane::Check, "clippy", Reads::Paths(RUST), NOTHING, &["clippy_all"]),
    tree(Lane::Check, "clippy-fixture", Reads::Paths(RUST), NOTHING, &["clippy_all", "--features", "suzatary/fixture", "--features", "suzatary-tooling/seams"]),
    tree(Lane::Check, "doc", Reads::Paths(RUST), NOTHING, &["env", "RUSTDOCFLAGS=-D warnings", "cargo", "doc", "--manifest-path", "app/Cargo.toml", "-q", "--workspace", "--no-deps", "--features", "suzatary/fixture"]),
    // Every test executable the tree half runs and the e2e fixture, built once.
    tree(Lane::Tests, "build", Reads::Paths(RUST), NOTHING, &["build_once"]),
    tree(Lane::Tests, "fence-plugin", Reads::Paths(RUST), RUNNERS, &["suzatary_fence"]).running(NIX_RUNS),
    tree(Lane::Tests, "test", Reads::Units(Units::Crates), NOTHING, &["rust_test"]),
    tree(Lane::Tests, "test-fixture", Reads::Units(Units::Crates), NOTHING, &["rust_test_fixture"]),
    tree(Lane::Tests, "script-guards", Reads::Paths(SCRIPT_GUARDS), NOTHING, &["cargo_app", "test", "-q", "--workspace", "--test", "script-guards"]),
    tree(Lane::Tests, "guards", Reads::Paths(Paths::All), NOTHING, &["cargo_app", "test", "-q", "--workspace", "--test", "guards"]),
    tree(Lane::Tests, "plugin-fence", Reads::Paths(RUST), NOTHING, &["cargo_app", "test", "-q", "--workspace", "--test", "fence"]),
    tree(Lane::Tests, "plugin-sync", Reads::Paths(RUST), NOTHING, &["cargo_app", "test", "-q", "--workspace", "--test", "plugin"]),
    tree(Lane::Tests, "plugin-check", Reads::Paths(RUST), RUNNERS, &["plugin_check"]),
    tree(Lane::Web, "web-inputs", Reads::Paths(WEB), RUNNERS, &["web_inputs"]).running(NIX_RUNS),
    tree(Lane::Web, "web-test", Reads::Units(Units::Files(TestDir::Test)), RUNNERS, &["web_units"])
        .running(Scripts::Runs(&[&["web-test.sh", "gen-tokens.mjs"], NIX])),
    tree(Lane::Web, "build-web", Reads::Loads(WEB_BUNDLE), RUNNERS, &["scripts/build-web.sh"]).running(NIX_RUNS),
    tree(Lane::Quiet, "e2e", Reads::Units(Units::Files(TestDir::E2e)), RUNNERS, &["e2e_scenes"])
        .running(Scripts::Runs(&[&["web-e2e.sh", "durations.sh", "e2e-servers.sh", "e2e-part.sh", "app-build.sh"], NIX])),
    tree(Lane::Nix, "public-tree", Reads::Paths(PUBLIC), RUNNERS, &["public_tree"]),
    tree(Lane::Nix, "nix-web", Reads::Loads(WEB_BUNDLE), RUNNERS, &["nix_web"]).running(NIX_RUNS),
    tree(Lane::Nix, "nix-module", Reads::Paths(Paths::All), RUNNERS, &["nix_module"]).running(NIX_RUNS),
    tree(Lane::Nix, "release-free", Reads::Paths(RUST), NOTHING, &["scripts/release-free.sh"])
        .running(Scripts::Runs(&[&["release-free.sh"], NIX])),
    // It reads the store and the daemon and writes under the cache.
    tree(Lane::Nix, "deployed-shape", Reads::Unkept, RUNNERS, &["deployed_shape"]),
    // What it reads beside the tree is a function of origin/master; without it, that part passes.
    tree(Lane::History, "changelog", Reads::Unkept, &[Beside::History], &["changelog_entry"]),
    // Lanes of their own, not heavy: their test runs overlap, and cargo's lock lets one compile at a
    // time. The tree's own binary, not the deployed one, holds each chain to its pin (`pins.toml`).
    live(Lane::LivePins, "live", Reads::Paths(LIVE), STORES, Command::Words(&["on_instance", "tree_app", "verify", "--pins"])),
    live(Lane::LiveAll, "live-all", Reads::Paths(LIVE), STORES, Command::LiveModules),
    // The leak guard reads every tracked file.
    live(Lane::LiveGuards, "live-guards", Reads::Unkept, STORES, Command::BoxGuards),
    live(Lane::LiveWeb, "web-live", Reads::Paths(WEB_LIVE), &[Beside::Stores, Beside::Runners], Command::Words(&["web_live"])),
    // The projection and the leak guard run in the early run, so a red leak guard stops it; the later run's deploy-build projects again (the store holds the tree) and builds.
    live(Lane::Deploy, "public-project", Reads::Unkept, NOTHING, Command::Words(&["public_project"])),
    live(Lane::Deploy, "public-check", Reads::Unkept, STORES, Command::Words(&["on_instance", "public_check"])),
    // The deploy's build, so the deploy of this commit finds every output in the store.
    live(Lane::Deploy, "deploy-build", Reads::Unkept, RUNNERS, Command::Words(&["public_tree"])),
    live(Lane::Deploy, "push-dry", Reads::Unkept, STORES, Command::Words(&["on_instance", "push_dry"])),
    // The pages over a copy of the owner's data tree, after every other step of the half and alone: its waits are budgets judged at the box's own load, not beside a compile.
    live(Lane::Quiet, "pages-live", Reads::Paths(WEB_LIVE), &[Beside::Stores, Beside::Runners], Command::Words(&["pages_live"])),
];
