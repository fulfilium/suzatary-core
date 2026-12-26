//! Typst compiled in this process: Prosopon's `typeset` crate, the same Rust the tab runs as
//! WebAssembly, so the box and the tab admit a text by one rule.
//!
//! The closed library has `html` and `plugin` removed from its global scope and from `std`, so
//! no spelling, field access or `eval` reaches either. Either world holds only the files a job
//! sets: no package, no clock, no font but the ones [`draw`] adds. The compile has no time bound, so
//! the box runs it in a child it can kill ([`closed`]).

pub mod closed;

pub use closed::Closed;

use suzatary_base::capability::{Diagnostic, Rejected, Typeset};
use suzatary_todo::printing::{Print, Printed};
use suzatary_todo::template::{Job, Library};

/// Compiling a job: a template called with a value, or a lone text.
pub trait Compiler: Sync + Send {
    fn compile(&self, job: &Job) -> Result<String, Rejected>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct InProcess;

impl Compiler for InProcess {
    fn compile(&self, job: &Job) -> Result<String, Rejected> {
        compile(job)
    }
}

impl Typeset for InProcess {
    fn closed(&self, source: &str) -> Result<String, Rejected> {
        compile(&Job::text(source))
    }
}

impl Print for InProcess {
    fn print(&self, job: &Job) -> Result<Printed, Rejected> {
        print(job)
    }
}

/// The job as HTML, in a world with no font.
pub fn compile(job: &Job) -> Result<String, Rejected> {
    compile_with(job, &[])
}

/// The job as HTML, set in typst's own faces, so a picture holds the same outlines on every machine.
pub fn draw(job: &Job) -> Result<String, Rejected> {
    compile_with(job, &typst_assets::fonts().collect::<Vec<_>>())
}

fn compile_with(job: &Job, faces: &[&[u8]]) -> Result<String, Rejected> {
    match world(job, faces)?.compile_html(&job.main) {
        Ok(compiled) => Ok(compiled.html),
        Err(said) => Err(refusal(job, said)),
    }
}

/// One job as a PDF, set in the bundled faces.
pub fn print(job: &Job) -> Result<Printed, Rejected> {
    let faces = typst_assets::fonts().collect::<Vec<_>>();
    match world(job, &faces)?.compile_pdf(&job.main) {
        Ok(compiled) => Ok(Printed {
            pdf: compiled.bytes,
            pages: compiled.pages,
            undrawn: compiled.undrawn,
        }),
        Err(said) => Err(refusal(job, said)),
    }
}

fn world(job: &Job, faces: &[&[u8]]) -> Result<::typeset::Typesetter, Rejected> {
    let mut typesetter = ::typeset::Typesetter::new(match job.library {
        Library::Closed => ::typeset::Library::Closed,
        Library::Open => ::typeset::Library::Open,
    });
    for face in faces {
        typesetter.add_font(face.to_vec());
    }
    for (key, text) in &job.files {
        typesetter.set_file(key, text).map_err(Rejected::whole)?;
    }
    typesetter
        .set_file("/state.json", &job.state)
        .map_err(Rejected::whole)?;
    Ok(typesetter)
}

fn refusal(job: &Job, said: Vec<::typeset::Diagnostic>) -> Rejected {
    Rejected {
        diagnostics: said
            .into_iter()
            .filter(|d| d.severity == ::typeset::Severity::Error)
            .map(|d| located(job, d))
            .collect(),
    }
}

/// An error's UTF-16 range over the compiled file becomes the byte span the core counts in.
fn located(job: &Job, said: ::typeset::Diagnostic) -> Diagnostic {
    let text = job.main_text();
    Diagnostic {
        span: said
            .place
            .filter(|place| place.file == job.main)
            .map(|place| byte(text, place.from)..byte(text, place.to)),
        message: said.message,
        hints: said.hints,
    }
}

/// The byte offset of a UTF-16 offset into `text`, clamped to its end.
fn byte(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (at, c) in text.char_indices() {
        if units >= utf16 {
            return at;
        }
        units += c.len_utf16();
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    fn text(source: &str) -> Result<String, Rejected> {
        compile(&Job::text(source))
    }

    fn refused(source: &str) -> String {
        text(source).expect_err(source).said(source)
    }

    #[test]
    fn html_and_plugin_are_unreachable_by_any_spelling() {
        assert_eq!(
            refused("#html.elem(\"b\")[x]"),
            "1:2: unknown variable: html"
        );
        assert!(refused("#std.html.elem(\"b\")[x]").contains("does not contain `html`"));
        assert!(refused("#eval(\"html.elem(\\\"b\\\")[x]\")").contains("unknown variable: html"));
        assert!(refused("#eval(\"std.html\")").contains("does not contain `html`"));
        assert!(refused("#plugin(\"x.wasm\")").contains("unknown variable: plugin"));
        assert!(refused("#std.plugin").contains("does not contain `plugin`"));
        let probed = text("#if \"html\" in dictionary(std) [yes] else [no]").expect("compiles");
        assert!(probed.contains("<p>no</p>"), "{probed}");
    }

    #[test]
    fn nothing_outside_the_text_exists() {
        for reaching in [
            "#read(\"/etc/passwd\")",
            "#import \"@preview/cetz:0.3.0\"",
            "#image(\"x.png\")",
        ] {
            let said = refused(reaching);
            assert!(said.contains("not found"), "{said}");
        }
        assert!(refused("#datetime.today()").contains("unable to get the current date"));
    }

    /// The vectors the tab's restricted project is held to (`web/test/typstedit.test.ts`): a text
    /// is admitted when it compiles and its page passes the tripwire.
    #[test]
    fn the_shared_vectors_are_admitted_and_refused_as_written() {
        #[derive(Deserialize)]
        struct Vector {
            text: String,
            admitted: bool,
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../api/tests/web/closed-world.json"
        );
        let vectors: Vec<Vector> =
            serde_json::from_str(&std::fs::read_to_string(path).expect("the vectors read"))
                .expect("the vectors parse");
        for v in vectors {
            let admitted = text(&v.text)
                .is_ok_and(|html| suzatary_base::tripwire::suspicious(&html).is_none());
            assert_eq!(admitted, v.admitted, "{}", v.text);
        }
    }

    /// The forms of an escaped title compile to its prose, so every stored body still renders.
    #[test]
    fn escaped_prose_compiles_to_itself() {
        let escaped = suzatary_base::escape::escape_markup("Pay $40 to ada@x.test [#1] *now*");
        let html = text(escaped.as_str()).expect("escaped prose compiles");
        assert!(html.contains("Pay $40 to ada@x.test [#1] *now*"), "{html}");
    }

    #[test]
    fn a_text_the_html_export_drops_from_still_compiles() {
        let html = text("kept #circle(radius: 1cm)").expect("a warning is not a refusal");
        assert!(html.contains("kept") && !html.contains("circle"), "{html}");
    }
}
