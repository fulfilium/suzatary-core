//! The inert render cache: test support, never production.

use suzatary_base::capability::Nothing;

use crate::secretary::locked_text::KeyName;
use crate::secretary::render_cache::RenderCache;

/// Nothing is rendered, so nothing is kept to forget.
impl RenderCache for Nothing {
    fn forget(&self, _: &KeyName) -> Result<(), String> {
        Ok(())
    }
}
