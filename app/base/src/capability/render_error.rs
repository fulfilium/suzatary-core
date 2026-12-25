/// Typst would not render this fragment.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// Typst refused the text, so the frontend shows its source.
    #[error("typst did not render the fragment: {0}")]
    Refused(String),
    /// The box could not ask typst; a later try may render the same text.
    #[error("typst is not available: {0}")]
    Unavailable(String),
    /// The fragment holds an element, an attribute or a URL typst never writes; refused whole.
    #[error("the rendered fragment is suspicious and was refused: {0}")]
    Suspicious(String),
}
