use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::agent::{answered, refused};
use crate::secretary::mail_page::{MailPage, describes_a_number, listed};
use crate::secretary::verb_answer::VerbAnswer;
use crate::secretary::verbs::{kept, mail_refusal};
use crate::secretary::{Call, SecretarySurface};
use crate::verb::Verb;
use suzatary_base::refusal::Refusal;
use suzatary_held::attachment::AttachmentId;
use suzatary_held::file_read::FileRead;
use suzatary_held::held_value::{HeldFile, Placeholder};
use suzatary_triage::mail::verbs;

/// A message as a PDF this conversation holds.
pub struct MailPdf;

#[derive(Deserialize, JsonSchema)]
pub struct MailPdfArgs {
    id: String,
}

impl Verb for MailPdf {
    type Surface = SecretarySurface;
    type Args = MailPdfArgs;
    type Answer = VerbAnswer;
    const NAME: &'static str = "mail_pdf";
    const DESCRIPTION: &'static str = "MAKE A MESSAGE A PDF the owner can open and print: `id` is the \
        one `show` takes. The page holds From, To, Cc, Date and Subject, then the message's words \
        unchanged, then its attachments' names; the attachments themselves are not in it. `held` \
        is the file's own placeholder: copy it WHOLE into your reply, on a line of its own, since \
        the owner opens the file from there and sees no file without it. `undrawn`, where it \
        stands, names letters the page could not draw, and `numbers` says that it prints a held \
        number or code as a description of it: tell the owner either one. It sends nothing. Call \
        it once for a message; the placeholder keeps working in this conversation.";

    fn run(call: &Call<'_>, args: MailPdfArgs) -> Result<VerbAnswer, Refusal> {
        let message = match call.caps.corpus.show(&args.id).map_err(|e| refused(&e))? {
            verbs::Show::Shown(message) => message,
            absent @ (verbs::Show::NotFound { .. } | verbs::Show::Ambiguous(_)) => {
                return Ok(VerbAnswer::from(answered(&absent)?));
            }
        };
        let attachments = call
            .caps
            .mail
            .attachments(&message.id)
            .map_err(|failed| mail_refusal(&failed))?;
        let names = || attachments.iter().map(|one| one.name.as_str());
        let page = MailPage::of(&message, names());
        let (printed, undrawn) = page
            .printed(call.caps.print)
            .map_err(|unmade| Refusal::internal(unmade.to_string()))?;

        let file = HeldFile::Kept {
            id: AttachmentId::of(&printed.pdf),
        };
        let name = page.file_name();
        let size = printed.pdf.len() as u64;
        let read = FileRead::of(&file, &name, "application/pdf", printed.pdf, |pdf| {
            call.caps.pdf.layer(pdf)
        })
        .map_err(Refusal::internal)?;
        if let FileRead::Withheld { why, .. } = &read {
            return Err(Refusal::unprocessable(format!(
                "no PDF was made of this message, which takes {} pages: {why}",
                printed.pages
            )));
        }
        let mut head = Map::new();
        head.insert("id".to_owned(), Value::from(args.id));
        head.insert("name".to_owned(), Value::from(name.as_str()));
        head.insert("pages".to_owned(), Value::from(printed.pages));
        head.insert(
            "held".to_owned(),
            Value::from(Placeholder::file(&file, &name, size).print()),
        );
        if !undrawn.is_empty() {
            head.insert(
                "undrawn".to_owned(),
                Value::from(format!(
                    "the page has no letter for {}, and says how many stood in each place",
                    listed(&undrawn)
                )),
            );
        }
        if describes_a_number(&message, names()) {
            head.insert(
                "numbers".to_owned(),
                Value::from(
                    "the page prints a description in place of each held number or code; the \
                     message itself shows it whole",
                ),
            );
        }
        VerbAnswer::reading(head, &file, &name, read, |bytes| kept(call.caps, bytes))
    }
}
