//! The renderer a tab's fold holds: none. A row's fields carry their keys and no HTML, which the
//! tab reads back from what this device kept of the box's renders.

use suzatary_base::capability::RenderError;
use suzatary_base::capability::{Rejected, Typeset};
use suzatary_base::escape::Escaped;
use suzatary_todo::render::{Cached, Html, Render};
use suzatary_todo::template::Called;

pub struct Unrendered;

const NONE: &str = "the tab's fold renders nothing";

impl Typeset for Unrendered {
    fn closed(&self, _source: &str) -> Result<String, Rejected> {
        Err(Rejected::whole(NONE))
    }
}

impl Render for Unrendered {
    fn html(&self, _markup: &Escaped) -> Result<Html, RenderError> {
        Err(RenderError::Unavailable(NONE.into()))
    }

    fn cached(&self, _markup: &Escaped) -> Cached {
        Cached::Awaited
    }

    fn warm(&self, _markup: &[Escaped]) -> usize {
        0
    }

    fn page(&self, _page: &Called) -> Result<Html, RenderError> {
        Err(RenderError::Unavailable(NONE.into()))
    }
}
