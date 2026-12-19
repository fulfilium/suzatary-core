//! The fence's lookup: the query is a URL, and each line of what it answers is one hit, so a
//! tape's answer says what the lookup returns.
//!
//! A line is `<title> <tab> <url> <tab> <snippet>`; a line of another shape fails the answer.

#[allow(clippy::same_length_and_capacity)]
mod bindings {
    wit_bindgen::generate!({
        path: ["../wit", "wit"],
        world: "suzatary:fence/lookuper",
        generate_all,
    });
}

use bindings::exports::suzatary::plugin::ask::{Guest, Hit};
use bindings::suzatary::plugin::fetch::{self, Request, Target};

struct Fence;

impl Guest for Fence {
    fn ask(query: String) -> Result<Vec<Hit>, String> {
        let response = fetch::fetch(&Request {
            target: Target::Url(query),
            headers: Vec::new(),
        })?;
        std::str::from_utf8(&response.body)
            .map_err(|_| "the body is not text")?
            .lines()
            .filter(|line| !line.is_empty())
            .map(hit)
            .collect()
    }
}

fn hit(line: &str) -> Result<Hit, String> {
    let mut fields = line.splitn(3, '\t');
    match (fields.next(), fields.next(), fields.next()) {
        (Some(title), Some(url), Some(snippet)) => Ok(Hit {
            title: title.to_owned(),
            url: url.to_owned(),
            snippet: snippet.to_owned(),
        }),
        _ => Err(format!("not a hit line: {line:?}")),
    }
}

bindings::export!(Fence with_types_in bindings);
