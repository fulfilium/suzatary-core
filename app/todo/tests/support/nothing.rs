//! The inert renderer: test support, never production.

use suzatary_base::capability::{Nothing, RenderError};
use suzatary_base::escape::Escaped;

use crate::render::{Cached, Html, Render};

impl Render for Nothing {
    fn html(&self, markup: &Escaped) -> Result<Html, RenderError> {
        Ok(Html::from_render(markup.as_str()))
    }
    fn cached(&self, markup: &Escaped) -> Cached {
        Cached::Drawn(Html::from_render(markup.as_str()))
    }
    fn warm(&self, markup: &[Escaped]) -> usize {
        markup.len()
    }
    fn page(&self, page: &crate::template::Called) -> Result<Html, RenderError> {
        Ok(Html::from_render(page.job().state.clone()))
    }
}
