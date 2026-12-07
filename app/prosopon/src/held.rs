use prodrome_json::FromJson;
use viewtree::Answer;
use viewtree::kit::Reading;

use crate::answered::read;
use crate::behind::Behind;

#[derive(Debug, Clone)]
pub struct Held<T> {
    pub reading: Reading<T>,
    pub behind: Option<Behind>,
}

impl<T> Held<T> {
    #[must_use]
    pub const fn loading() -> Self {
        Held {
            reading: Reading::Loading,
            behind: None,
        }
    }
}

impl<T: FromJson> Held<T> {
    #[must_use]
    pub fn of(reading: Reading<Answer>, behind: Option<Behind>) -> Self {
        Held {
            reading: read(reading),
            behind,
        }
    }
}
