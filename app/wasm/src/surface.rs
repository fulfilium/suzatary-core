//! The types of the core's surface, printed for the tab: `core.ts`, and the decoders of its answers,
//! `answers.ts`.

use suzatary_api::wire::{Core, Declarations, Names, core};
use suzatary_signatures::signatures::KeyStanding;
use suzatary_store::replica::{journal, objects};
use ts_rs::TypeVisitor;

use crate::{
    bars, decision, fetches, memo, object_rows, pulls, relist, seal, secretary, seek, session,
    telling,
};

/// What the core says to the tab as JSON, each with a decoder.
fn answers(visit: &mut impl TypeVisitor) {
    visit.visit::<KeyStanding>();
    visit.visit::<bars::BarLine>();
    visit.visit::<decision::Worded>();
    visit.visit::<fetches::FetchEffect>();
    visit.visit::<journal::Seen>();
    visit.visit::<memo::Do>();
    visit.visit::<memo::OnTable<'static>>();
    visit.visit::<memo::Plan>();
    visit.visit::<object_rows::HeldWrite>();
    visit.visit::<object_rows::Lacking>();
    visit.visit::<object_rows::Needed>();
    visit.visit::<object_rows::Posted>();
    visit.visit::<object_rows::Written>();
    visit.visit::<objects::Policy>();
    visit.visit::<pulls::PullStep>();
    visit.visit::<relist::Relisting>();
    visit.visit::<seal::LineAnswer>();
    visit.visit::<seal::MovedLines>();
    visit.visit::<seal::Releasable>();
    visit.visit::<seal::Took>();
    visit.visit::<secretary::Ahead<'static>>();
    visit.visit::<secretary::AnsweredBlock<'static>>();
    visit.visit::<secretary::Drawing<'static>>();
    visit.visit::<secretary::Lacks>();
    visit.visit::<secretary::Listing>();
    visit.visit::<secretary::Recorded>();
    visit.visit::<secretary::WindowSaid<'static>>();
    visit.visit::<seek::Step>();
    visit.visit::<seek::Withheld>();
    visit.visit::<session::Moved>();
    visit.visit::<telling::PostFailed>();
    visit.visit::<telling::ToTell>();
}

/// What the tab tells the core as JSON; the core reads it, so nothing here has a decoder.
fn arguments(visit: &mut impl TypeVisitor) {
    visit.visit::<bars::SyncTold>();
    visit.visit::<memo::Answered>();
    visit.visit::<memo::Meta>();
    visit.visit::<secretary::AskedCopy>();
    visit.visit::<secretary::AskedWindow>();
}

/// `web/src/wire/generated/core.ts` and `answers.ts` are written here.
#[test]
fn generates_the_core_surface() {
    let mut named = Names::default();
    answers(&mut named);
    let mut said = Declarations::default();
    answers(&mut said);
    arguments(&mut said);
    let Core { types, decoders } = core(&named, said).expect("every answer has a decoder");
    if let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") {
        let dir = std::path::Path::new(&dir);
        std::fs::create_dir_all(dir).expect("the export directory is writable");
        std::fs::write(dir.join("core.ts"), types).expect("core.ts is writable");
        std::fs::write(dir.join("answers.ts"), decoders).expect("answers.ts is writable");
    }
}
