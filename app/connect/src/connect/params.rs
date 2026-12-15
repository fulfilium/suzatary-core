//! What a person chooses for one connection.

use suzatary_base::drive_path::DrivePath;
use suzatary_base::sender::Sender;
use suzatary_health::health::{Label, Refused};
use suzatary_mail::mail::address::EmailAddress;

/// What a template reads, derived from the table it writes, so a template cannot read one shape
/// and write another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Nothing,
    Label,
    Address,
    /// A plugin account's address and the option its bundle's choice lists.
    Plugin,
    Folder,
    Sender,
}

impl Shape {
    #[must_use]
    pub const fn wanted(self) -> &'static str {
        match self {
            Shape::Nothing => "nothing",
            Shape::Label => "a label",
            Shape::Address => "an email address",
            Shape::Plugin => "an email address and one option of the bundle's choice",
            Shape::Folder => "a Drive folder",
            Shape::Sender => "a Firebase project number",
        }
    }

    #[must_use]
    pub const fn asked(self) -> &'static str {
        match self {
            Shape::Nothing => "reply to go ahead, and the card that connects it comes next",
            Shape::Label => {
                "reply with a name for it, such as Work, and the card that connects it comes next"
            }
            Shape::Address => {
                "reply with its email address, and the card that connects it comes next"
            }
            Shape::Plugin => {
                "reply with its email address and which of the bundle's options it uses, and the \
                 card that connects it comes next"
            }
            Shape::Folder => {
                "reply with the folder's path in your Drive, such as /Documents/Taxes, and the \
                 card that lets the secretary read it comes next"
            }
            Shape::Sender => {
                "reply with the Firebase project's number, and the card that connects it comes next"
            }
        }
    }
}

/// The parameters of one connection: a person or a model chooses these, so none of them holds a
/// value that grants access.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Params {
    Nothing,
    Label(Label),
    Address(EmailAddress),
    /// The option is checked against the bundle's choice where the connection is written.
    Plugin {
        email: EmailAddress,
        choice: String,
    },
    Folder(DrivePath),
    Sender(Sender),
}

impl Params {
    /// The address of a plugin account and the option it chose, none for a bundle that offers no
    /// choice.
    #[must_use]
    pub fn plugin_account(&self) -> Option<(&EmailAddress, Option<&str>)> {
        match self {
            Params::Plugin { email, choice } => Some((email, Some(choice))),
            Params::Address(email) => Some((email, None)),
            Params::Nothing | Params::Label(_) | Params::Folder(_) | Params::Sender(_) => None,
        }
    }

    #[must_use]
    pub const fn shape(&self) -> Shape {
        match self {
            Params::Nothing => Shape::Nothing,
            Params::Label(_) => Shape::Label,
            Params::Address(_) => Shape::Address,
            Params::Plugin { .. } => Shape::Plugin,
            Params::Folder(_) => Shape::Folder,
            Params::Sender(_) => Shape::Sender,
        }
    }

    /// One string per parameter, as a stored act carries them; [`Params::parse`] reads them back.
    #[must_use]
    pub fn texts(&self) -> Vec<String> {
        match self {
            Params::Nothing => Vec::new(),
            Params::Label(label) => vec![label.shown()],
            Params::Address(email) => vec![email.as_str().to_owned()],
            Params::Plugin { email, choice } => {
                vec![email.as_str().to_owned(), choice.clone()]
            }
            Params::Folder(folder) => vec![folder.to_string()],
            Params::Sender(sender) => vec![sender.as_str().to_owned()],
        }
    }

    /// # Errors
    /// [`Refused::Param`] naming a parameter that did not parse, or [`Refused::Params`] when
    /// `shape` does not take that many texts.
    pub fn parse(shape: Shape, template: &str, texts: &[String]) -> Result<Self, Refused> {
        let email = |text: &str| {
            EmailAddress::new(text).map_err(|refused| Refused::Param {
                param: "email",
                said: refused.message().to_owned(),
            })
        };
        let wrong = || Refused::Params {
            template: template.to_owned(),
            wanted: shape.wanted(),
        };
        Ok(match (shape, texts) {
            (Shape::Nothing, []) => Params::Nothing,
            (Shape::Label, [label]) => Params::Label(Label::parse(label)?),
            (Shape::Address, [address]) => Params::Address(email(address)?),
            (Shape::Plugin, [address, choice]) => Params::Plugin {
                email: email(address)?,
                choice: choice.clone(),
            },
            (Shape::Folder, [folder]) => Params::Folder(folder.parse().map_err(
                |refused: suzatary_base::drive_path::DrivePathError| Refused::Param {
                    param: "folder",
                    said: refused.to_string(),
                },
            )?),
            (Shape::Sender, [sender]) => Params::Sender(Sender::try_from(sender.clone()).map_err(
                |said| Refused::Param {
                    param: "sender",
                    said,
                },
            )?),
            _ => return Err(wrong()),
        })
    }
}
