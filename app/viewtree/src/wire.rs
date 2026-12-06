//! `FromJson` for the generic types a host reads, which `#[derive(FromJson)]` refuses: an enum
//! that serde tags `type`, read as the derive reads it.

use prodrome_json::{At, Claimed, FromJson, Obj, Refused, Unknown, View};

use crate::answer::Answer;
use crate::kit::Reading;

/// The object `at` holds and the variant its `type` names.
///
/// # Errors
/// A value that is not an object, or an object without a string `type`.
pub fn tagged(at: At<'_>) -> Result<(Obj<'_>, &str), Refused> {
    let object = at.object()?;
    Ok((object, object.tag("type", Claimed::Empty)?))
}

/// The members of a variant `object` named `names`, found as serde finds them under the tag.
///
/// # Errors
/// A member given twice.
pub fn members<'t, const N: usize>(
    object: Obj<'t>,
    names: &'static [&'static str; N],
) -> Result<[Option<At<'t>>; N], Refused> {
    let mut slots = [None; N];
    let claimed = Claimed::Also(&["type"], &Claimed::Empty);
    object.slots(names, &mut slots, Unknown::Pass, View::Whole(claimed))?;
    Ok(slots)
}

impl<T: FromJson> FromJson for Reading<T> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let (object, tag) = tagged(at)?;
        match tag {
            "Loading" => Ok(Reading::Loading),
            "Error" => {
                let [e] = members(object, &["e"])?;
                Ok(Reading::Error {
                    e: object.get(e, "e")?,
                })
            }
            "Val" => {
                let [v] = members(object, &["v"])?;
                Ok(Reading::Val {
                    v: object.get(v, "v")?,
                })
            }
            other => Err(Obj::unknown_tag(
                "type",
                other,
                &["Loading", "Error", "Val"],
            )),
        }
    }
}

impl<B: FromJson> FromJson for Answer<B> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let (object, tag) = tagged(at)?;
        match tag {
            "Done" => {
                let [body] = members(object, &["body"])?;
                Ok(Answer::Done {
                    body: object.get(body, "body")?,
                })
            }
            "Refused" => {
                let [status, words] = members(object, &["status", "words"])?;
                Ok(Answer::Refused {
                    status: object.get(status, "status")?,
                    words: object.get(words, "words")?,
                })
            }
            other => Err(Obj::unknown_tag("type", other, &["Done", "Refused"])),
        }
    }
}
