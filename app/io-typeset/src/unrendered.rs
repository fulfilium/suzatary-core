//! The render cache of a reader that draws no answer: it keeps none, so forgetting one succeeds,
//! and opening it touches no directory.

use suzatary_memory::secretary::locked_text::KeyName;
use suzatary_memory::secretary::render_cache::RenderCache;

#[derive(Debug, Clone, Copy, Default)]
pub struct Unrendered;

impl RenderCache for Unrendered {
    fn forget(&self, _slot: &KeyName) -> Result<(), String> {
        Ok(())
    }
}
