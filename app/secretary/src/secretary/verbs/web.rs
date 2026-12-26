use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::secretary::verbs::FilingArgs;
use crate::secretary::{Call, SecretarySurface};
use crate::verb::Verb;
use suzatary_base::refusal::Refusal;
use suzatary_conversations::secretary::taint;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_services::web::{AllowRule, SearchQuery, WebError, WebRequest};

/// Read the web: a search or an allowed host at once, any other page on a tap.
pub struct Web;

#[derive(Deserialize, JsonSchema)]
pub struct WebArgs {
    search: Option<String>,
    url: Option<String>,
    always: Option<String>,
    #[serde(flatten)]
    filing: FilingArgs,
}

impl Verb for Web {
    type Surface = SecretarySurface;
    type Args = WebArgs;
    type Answer = Value;
    const NAME: &'static str = "web";
    const DESCRIPTION: &'static str = "READ THE WEB: `search` for words, or `url` to read one page (give \
        exactly one). A search, and a page on a host the owner has allowed, runs at \
        once and answers as text. Any other page is ASKED: it is stored as a \
        request they see whole on a card and tap or dismiss, and the page \
        arrives in this conversation if they tap. So never put anything private \
        in a URL or a query, since that is what leaves the box; search for \
        the public question, not their case.\n\n\
        In a round that has already read mail, a todo, an attachment, a \
        document, a repository, a page or an old answer, every request is ASKED, a \
        search and an allowed host's too.\n\n\
        `always` is an optional rule to offer as \"Always allow\" on that card: \
        `host.example`, `*.example.org` for a domain and its subdomains, either \
        followed by `/path` to narrow it. Offer one only for a site they will \
        plainly want read again (official docs, a government site); they decide. It \
        names a site, so it goes with `url` alone. \
        A redirect within one site is followed; one to another site answers the \
        new address, which is a new request. One tap ends a request, with the \
        page or with why none came; to try again, ask again, with `revises` \
        naming the older request's card. `why` and `sources` are required as \
        for proposals.";

    fn run(call: &Call<'_>, args: WebArgs) -> Result<Value, Refusal> {
        let reasons = args.filing.reasons()?;
        let request = match (args.search, args.url) {
            (Some(words), None) => WebRequest::Search {
                query: SearchQuery::try_from(words)
                    .map_err(|failed| Refusal::bad_request(format!("search: {failed}")))?,
            },
            (None, Some(url)) => WebRequest::Fetch {
                url: url
                    .parse()
                    .map_err(|failed: WebError| Refusal::bad_request(format!("url: {failed}")))?,
            },
            _ => return Err(Refusal::bad_request("give exactly one of search or url")),
        };
        let rule = args
            .always
            .map(|text| {
                text.parse::<AllowRule>()
                    .map_err(|failed| Refusal::bad_request(format!("always: {failed}")))
            })
            .transpose()?;
        if rule.is_some() && matches!(request, WebRequest::Search { .. }) {
            return Err(Refusal::bad_request(
                "always names a site, and a search is on none: give it with url",
            ));
        }
        // A round that has read mail may be asking on that mail's behalf, and a fetch carries its
        // URL off the box, so there every request is asked, as `remember` asks.
        let read_outside = call.sent == taint::Taint::Tainted;
        if !read_outside && request.untapped(&call.caps.web.allow_rules()) {
            return Ok(match call.caps.web.perform(&request) {
                Ok(answer) => json!({
                    "url": answer.url,
                    "status": answer.status,
                    "text": answer.text,
                }),
                Err(failed) => json!({ "failed": failed.to_string() }),
            });
        }
        let sentence = request.sentence();
        let carded = args
            .filing
            .file(call, Proposal::Act(Act::Web { request, rule }), &reasons)?;
        Ok(json!({
            "asked": carded.index,
            "request": sentence,
            "next": if read_outside {
                "this round has read something that is not the owner's own words, so \
                 every request is asked; the page arrives here as a turn if they tap it"
            } else {
                "no rule allows this host, so the owner was asked; the page arrives here as a turn if they tap it"
            },
        }))
    }
}
