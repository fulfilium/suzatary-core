//! The fence's sink: every line of the object is one request, so a tape's object says what the
//! host must send or refuse.
//!
//! A line is `<method> <url> <grant> <body>`: `post` or `put`, a URL, a grant's name or `-` for
//! none, and the rest of the line as the body. A body `@N` is N bytes, for a request past the cap.

#[allow(clippy::same_length_and_capacity)]
mod bindings {
    wit_bindgen::generate!({
        path: ["../wit", "wit"],
        world: "suzatary:fence/sinker",
        generate_all,
    });
}

use bindings::exports::suzatary::plugin::render::{Guest, Header, Method, Request};

struct Fence;

impl Guest for Fence {
    fn render(object: Vec<u8>) -> Result<Vec<Request>, String> {
        String::from_utf8(object)
            .map_err(|_| "the object is not text")?
            .lines()
            .filter(|line| !line.is_empty())
            .map(request)
            .collect()
    }
}

fn request(line: &str) -> Result<Request, String> {
    let mut words = line.splitn(4, ' ');
    let (Some(method), Some(url), Some(grant)) = (words.next(), words.next(), words.next()) else {
        return Err(format!("not a request line: {line:?}"));
    };
    let body = words.next().unwrap_or_default();
    Ok(Request {
        method: match method {
            "post" => Method::Post,
            "put" => Method::Put,
            other => return Err(format!("no method {other:?}")),
        },
        url: url.to_owned(),
        headers: vec![Header {
            name: "Title".to_owned(),
            value: "Suzatary".to_owned(),
        }],
        body: match body.strip_prefix('@').map(str::parse::<usize>) {
            Some(Ok(bytes)) => vec![b'x'; bytes],
            Some(Err(_)) | None => body.as_bytes().to_vec(),
        },
        grant: Some(grant).filter(|grant| *grant != "-").map(str::to_owned),
    })
}

bindings::export!(Fence with_types_in bindings);
