//! The inert renderer: test support, never production.

use std::collections::BTreeSet;

use suzatary_base::capability::{Nothing, Rejected, RenderError};
use suzatary_base::escape::Escaped;

use crate::printing::{Print, Printed};
use crate::render::{Cached, Html, Render};
use crate::template::Job;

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

/// The page's data, in place of a PDF.
impl Print for Nothing {
    fn print(&self, job: &Job) -> Result<Printed, Rejected> {
        Ok(Printed {
            pdf: job.state.clone().into_bytes(),
            pages: 1,
            undrawn: BTreeSet::new(),
        })
    }
}
