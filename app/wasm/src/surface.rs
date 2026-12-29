//! The types of the core's surface, printed for the tab: `core.ts` and the decoders of its answers,
//! `answers.ts`; and what its device host, `web/src/prodrome`, reads, `machines.ts` and `spoken.ts`,
//! which name nothing of the application.

use suzatary_api::wire::{Core, Declarations, Names, core};
use suzatary_signatures::signatures::KeyStanding;
use suzatary_store::replica::{journal, objects};
use ts_rs::TypeVisitor;

use crate::{
    bars, chain, chains, decision, fetches, inbox_thread, left_out, memo, object_rows, pulls,
    relist, seal, secretary, seek, telling,
};

/// What the core says to the tab as JSON, each with a decoder.
fn answers(visit: &mut impl TypeVisitor) {
    visit.visit::<KeyStanding>();
    visit.visit::<bars::BarLine>();
    visit.visit::<chain::ChainStanding>();
    visit.visit::<chain::Unsent>();
    visit.visit::<chain::UnsentWrites>();
    visit.visit::<chains::ChainHeld>();
    visit.visit::<decision::Worded>();
    visit.visit::<inbox_thread::OwnTap>();
    visit.visit::<left_out::Printed>();
    visit.visit::<left_out::Tips>();
    visit.visit::<memo::Do>();
    visit.visit::<memo::OnTable<'static>>();
    visit.visit::<memo::Plan>();
    visit.visit::<object_rows::Lacking>();
    visit.visit::<object_rows::Needed>();
    visit.visit::<object_rows::Posted>();
    visit.visit::<object_rows::Written>();
    visit.visit::<objects::Policy>();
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
    visit.visit::<telling::PostFailed>();
    visit.visit::<telling::ToTell>();
}

/// What the core's machines say to the device host as JSON, each with a decoder.
fn spoken(visit: &mut impl TypeVisitor) {
    visit.visit::<fetches::FetchEffect>();
    visit.visit::<journal::Seen>();
    visit.visit::<object_rows::HeldWrite>();
    visit.visit::<pulls::PullStep>();
}

/// What the tab tells the core as JSON; the core reads it, so nothing here has a decoder.
fn arguments(visit: &mut impl TypeVisitor) {
    visit.visit::<bars::SyncTold>();
    visit.visit::<left_out::Told>();
    visit.visit::<memo::Answered>();
    visit.visit::<memo::Meta>();
    visit.visit::<secretary::AskedCopy>();
    visit.visit::<secretary::AskedWindow>();
}

/// The files of `web/src/wire/generated` this module prints are written here.
#[test]
fn generates_the_core_surface() {
    let mut named = Names::default();
    answers(&mut named);
    let mut declared = Declarations::default();
    answers(&mut declared);
    arguments(&mut declared);
    write("core", "answers", &named, declared);

    let mut named = Names::default();
    spoken(&mut named);
    let mut declared = Declarations::default();
    spoken(&mut declared);
    write("machines", "spoken", &named, declared);
}

#[cfg(test)]
fn write(types_file: &str, decoders_file: &str, named: &Names, declared: Declarations) {
    let Core { types, decoders } =
        core(types_file, decoders_file, named, declared).expect("every answer has a decoder");
    if let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") {
        let dir = std::path::Path::new(&dir);
        std::fs::create_dir_all(dir).expect("the export directory is writable");
        for (file, text) in [(types_file, types), (decoders_file, decoders)] {
            std::fs::write(dir.join(format!("{file}.ts")), text).expect("the file is writable");
        }
    }
}
