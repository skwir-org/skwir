//! Mermaid diagrams in fenced code blocks (```` ```mermaid ````), drawn as
//! the pictures they describe, when `skwir-mermaid-worker` is installed
//! (`skwir_platform::diagram`): a page's diagrams together, once it is
//! read, each kept as its SVG and drawn at the scale it is shown at. On
//! white: Mermaid's default theme is dark text on nothing, which a dark
//! panel would swallow.
use skwir_core::{CancelToken, inspection::Block};
use skwir_platform::diagram;

/// What a diagram is drawn on.
const GROUND: [u8; 3] = [255, 255, 255];

/// Draw the diagrams of `blocks`; one that cannot be drawn (no helper, a
/// kind merman does not know, a mistake) stays code.
pub fn draw(blocks: &mut [Block], cancel: &CancelToken) {
    diagram::draw(blocks, Some(GROUND), cancel);
}
