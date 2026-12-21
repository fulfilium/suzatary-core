//! A failing step's lines where a reviewer of a pull request sees them first: an `::error`
//! workflow command, which GitHub shows on the job's check, and the job's summary page.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::PathBuf;

/// The gate runs on GitHub Actions, and this is the file its summary page is read from.
pub(super) struct Annotations {
    summary: PathBuf,
}

impl Annotations {
    /// `None` off GitHub Actions, where the report says nothing more.
    pub(super) fn from_env() -> Option<Self> {
        (std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true")).then_some(())?;
        let summary = std::env::var_os("GITHUB_STEP_SUMMARY")?;
        Some(Self {
            summary: summary.into(),
        })
    }

    /// Prints the workflow command and appends the same lines to the summary.
    pub(super) fn failed(&self, step: &str, lines: &[&str]) {
        eprintln!("{}", command(step, lines));
        let written = OpenOptions::new()
            .append(true)
            .open(&self.summary)
            .and_then(|mut file| file.write_all(summary_block(step, lines).as_bytes()));
        if let Err(error) = written {
            eprintln!("the job summary was not written: {error}");
        }
    }
}

fn command(step: &str, lines: &[&str]) -> String {
    format!(
        "::error title={}::{}",
        escape(step, true),
        escape(&lines.join("\n"), false)
    )
}

fn summary_block(step: &str, lines: &[&str]) -> String {
    format!("### {step}\n\n````\n{}\n````\n\n", lines.join("\n"))
}

/// GitHub's escapes for a workflow command; a property also escapes `:` and `,`.
fn escape(text: &str, property: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '%' => out.push_str("%25"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            ':' if property => out.push_str("%3A"),
            ',' if property => out.push_str("%2C"),
            c => out.push(c),
        }
    }
    out
}
