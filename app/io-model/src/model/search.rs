//! A web search through the model's own search tool, in a call that holds the query and nothing
//! else.

use std::time::Duration;

use serde::Deserialize;
use suzatary_conversations::secretary::model::ModelError;
use suzatary_services::web::SearchQuery;

use super::ClaudeCli;

/// The one call to `claude` that is given a tool. It is no [`Model`], and [`Searcher::search`]
/// takes a query alone, so no round that holds the record or a conversation can be run with it.
///
/// [`Model`]: suzatary_conversations::secretary::model::Model
#[derive(Debug, Clone)]
pub struct Searcher(ClaudeCli);

/// A page the search found. Both fields are text from outside.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Hit {
    pub title: String,
    pub url: String,
}

const TIMEOUT: Duration = Duration::from_secs(90);

/// How the CLI begins the entry it puts where a list of pages would stand, when a search failed.
const ERROR: &str = "Web search error";

/// A line of the stream that carries what a tool answered.
#[derive(Deserialize)]
struct Answered {
    tool_use_result: Searched,
}

#[derive(Deserialize)]
struct Searched {
    results: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Entry {
    Found { content: Vec<Hit> },
    Said(String),
}

impl Searcher {
    #[must_use]
    pub fn new(cli: ClaudeCli) -> Self {
        Self(cli.with_timeout(TIMEOUT))
    }

    /// The pages found, none of them when the search ran and found nothing.
    ///
    /// # Errors
    /// When the model is out of reach or refuses, and when no search ran.
    pub fn search(&self, query: &SearchQuery) -> Result<Vec<Hit>, ModelError> {
        let token = self.0.signed()?;
        let cmd = self
            .0
            .command(argv(&self.0.model), asking(query), token.as_ref());
        let (out, _) = self.0.printed(&cmd)?;
        hits(&out)
    }
}

/// The search tool and no other, no MCP server and no settings file. The fence of
/// [`super::argv`] is absent because it denies every tool.
fn argv(model: &str) -> Vec<String> {
    [
        "-p",
        "--model",
        model,
        "--output-format",
        "stream-json",
        "--verbose",
        "--no-session-persistence",
        "--tools",
        "WebSearch",
        "--allowedTools",
        "WebSearch",
        "--strict-mcp-config",
        "--setting-sources",
        "",
    ]
    .map(str::to_owned)
    .to_vec()
}

fn asking(query: &SearchQuery) -> String {
    format!(
        "Search the web once, with exactly the words on the last line, then answer \"done\".\n\n{}",
        query.as_str()
    )
}

/// What the search tool itself answered. The model's own words about it are never read.
fn hits(out: &str) -> Result<Vec<Hit>, ModelError> {
    let entries = out
        .lines()
        .filter_map(|line| serde_json::from_str::<Answered>(line).ok())
        .flat_map(|line| line.tool_use_result.results);
    let mut found: Option<Vec<Hit>> = None;
    let mut error = None;
    for entry in entries {
        match entry {
            Entry::Found { content } => found.get_or_insert_default().extend(content),
            Entry::Said(said) if said.starts_with(ERROR) => error = Some(said),
            Entry::Said(_) => {}
        }
    }
    found.ok_or_else(|| {
        ModelError::Failed(error.unwrap_or_else(|| "the model ran no search".to_owned()))
    })
}
