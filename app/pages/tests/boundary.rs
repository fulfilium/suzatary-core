use suzatary_api::wire::{Declarations, exported};
use ts_rs::TypeVisitor;
use viewtree::Runtime;

use suzatary_pages::runtime::{Context, Effect, Gate, Input, Reach};
use suzatary_pages::settings::{Act, Ask, Flags, Msg, Section, Settings};
use viewtree::Answer;

/// The framework's generic types, with this application's types as their parameters (`runtime.rs`).
const APPLICATION: &str = "
export type Effect<A> = prosopon.Effect<A, AppEffect<A>>;
export type Input<H, A, S> = prosopon.Input<Context, H, A, S>;
export type Sub = prosopon.Sub<Local, KeyKind>;
";

/// `web/src/wire/generated/pages.ts` is declared here, once.
#[test]
fn generates_the_pages_boundary_types() {
    use suzatary_pages::{mail, message, runtime, settings, thread};
    let mut d = Declarations::default();
    d.visit::<runtime::Effect<viewtree::Handle>>();
    d.visit::<runtime::AppEffect<viewtree::Handle>>();
    d.visit::<runtime::Input<viewtree::Handle, viewtree::Handle, viewtree::Handle>>();
    d.visit::<prosopon::Reply<viewtree::Handle, viewtree::Handle>>();
    d.visit::<viewtree::SubPatch<viewtree::Handle, runtime::Sub>>();
    d.visit::<runtime::Local>();
    d.visit::<runtime::Offered>();
    d.visit::<runtime::KeyKind>();
    d.visit::<mail::Flags>();
    d.visit::<settings::Flags>();
    d.visit::<settings::ThisDevice>();
    d.visit::<suzatary_pages::inbox::Flags>();
    d.visit::<suzatary_pages::pending::Asks>();
    d.visit::<suzatary_pages::waiting::InboxRead>();
    d.visit::<suzatary_pages::secretary::Flags>();
    d.visit::<suzatary_pages::secretary::Streamed>();
    d.visit::<suzatary_pages::conversation::Flags>();
    d.visit::<suzatary_pages::conversation::Windowed>();
    d.visit::<suzatary_pages::composer::Read>();
    d.visit::<suzatary_pages::conversations::Flags>();
    d.visit::<suzatary_pages::needsyou::Flags>();
    d.visit::<suzatary_pages::needsyou::Route>();
    d.visit::<runtime::Scrolled>();
    d.visit::<suzatary_pages::part::Part>();
    d.visit::<suzatary_base::thirty::Days>();
    d.visit::<runtime::LocalAnswers>();
    d.visit::<message::At>();
    d.visit::<thread::At>();
    d.visit::<suzatary_pages::unknown::At>();
    d.visit::<suzatary_pages::sheet::Flags>();
    d.visit::<prosopon::Nothing>();
    d.visit::<suzatary_pages::calendar::At>();
    d.visit::<suzatary_pages::briefing::At>();
    d.visit::<suzatary_pages::todo::Flags>();
    d.visit::<suzatary_pages::todos::Flags>();
    d.visit::<runtime::Keyed>();
    d.visit::<suzatary_pages::typstlist::Flags>();
    d.visit::<suzatary_pages::desk::Shown>();
    d.visit::<suzatary_pages::desk::Dock>();
    d.visit::<suzatary_pages::desk::Opening>();
    d.visit::<suzatary_pages::desk::Said>();
    d.visit::<suzatary_pages::shell::Ask>();
    suzatary_pages::machines(&mut d);
    d.visit::<suzatary_pages::shell::Answered>();
    d.visit::<suzatary_pages::shell::Pressed>();
    d.visit::<viewtree::Navigate<String>>();
    d.visit::<viewtree::Requested<String, suzatary_pages::desk::Origin>>();
    let hosted = {
        let mut h = Declarations::default();
        h.visit::<tileshost::Drawing<()>>();
        h.out
    };
    let mut out = String::from(
        "// GENERATED FROM app/pages/src BY `cargo test -p suzatary-pages`. DO NOT EDIT.\n",
    );
    out.push_str("import type { At, Verdicts } from \"./viewtree\"\n");
    out.push_str("import type * as prosopon from \"./prosopon\"\n");
    out.push_str("import type { Drawing, Opens } from \"./tileshost\"\n");
    out.push_str("\nexport ");
    out.push_str(suzatary_api::wire::SPEC_NODE);
    out.push('\n');
    d.out.retain(|decl| {
        !viewtree::contract::declares(decl)
            && !prosopon::contract::declares(decl)
            && !viewtree::contract::declares_in(&hosted, decl)
    });
    exported(&mut out, d.out);
    out.push_str(APPLICATION);
    out.push_str(&suzatary_pages::verdict::typescript());
    if let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") {
        std::fs::create_dir_all(&dir).expect("the export directory is writable");
        std::fs::write(std::path::Path::new(&dir).join("pages.ts"), out)
            .expect("pages.ts is writable");
    }
}

/// `web/static/look.css`. The library follows the device's theme alone, and a person can choose one here (`data-theme` on the
/// root), so its dark block is written twice: for a dark device unless light is chosen, and for the choice of dark.
fn stylesheet() -> String {
    const OPENS: &str = "@media (prefers-color-scheme: dark) {\n  :root {\n";
    const CLOSES: &str = "  }\n}\n";
    let written = components::look::tokens_css(&suzatary_pages::look::LOOK);
    let (day, rest) = written
        .split_once(OPENS)
        .expect("the library writes one dark block");
    let (night, still) = rest.split_once(CLOSES).expect("the dark block ends");
    format!(
        "{day}@media (prefers-color-scheme: dark) {{\n  :root:not([data-theme=\"light\"]) {{\n{night}{CLOSES}\n\
         :root[data-theme=\"dark\"] {{\n{night}}}\n{still}"
    )
}

/// A stale stylesheet is rewritten and the test fails, so the next run passes and the change is in the diff.
#[test]
fn the_look_has_its_stylesheet_and_its_typefaces() {
    let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/static");
    let current = stylesheet();
    for named in current.split("url(\"").skip(1) {
        let (file, _) = named.split_once('"').expect("a url ends");
        assert!(web.join(file).is_file(), "web/static lacks {file}");
    }
    let path = web.join("look.css");
    if std::fs::read_to_string(&path).is_ok_and(|held| held == current) {
        return;
    }
    std::fs::write(&path, &current).expect("look.css is writable");
    panic!("web/static/look.css was stale and is rewritten; commit it");
}

/// An act the box refused says so in the box's words and may be tapped again.
#[test]
fn a_refused_act_says_so_and_may_be_tapped_again() {
    let (mut rt, _) = Runtime::<Settings>::start(Flags {
        at: Section::Top,
        context: Context {
            gate: Gate::Writes,
            reach: Reach::Writes,
            offsets: Vec::new(),
            keys: suzatary_pages::runtime::Keys::Touch,
            opens: suzatary_pages::runtime::Opens::Over,
            clock: None,
            actor: None,
        },
    });
    let pair = || Act::Pair {
        code: "BCDF-GHJK".to_owned(),
    };
    let (_, first) = rt.step(Msg::Run(pair()));
    assert!(
        matches!(&first[..], [Effect::Post { ask: Ask::Run(ask), path, .. }] if *ask == pair() && path == "/api/devices/ask"),
        "{first:?}"
    );
    let answered = Input::Answered {
        ask: Ask::Run(pair()),
        answer: Answer::Refused {
            status: 403,
            words: "That code is used.".to_owned(),
        },
    };
    let (_, said) = rt.step(Msg::Host(Box::new(answered)));
    assert_eq!(
        said,
        Vec::new(),
        "the refusal is drawn under the code, not toasted"
    );
    assert!(format!("{:?}", rt.model()).contains("That code is used."));
    let (_, again) = rt.step(Msg::Run(pair()));
    assert_eq!(again.len(), 1, "a refused act may be tapped again");
}
