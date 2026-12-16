//! Mermaid diagrams in fenced code blocks (```` ```mermaid ````), drawn as
//! the pictures they describe, when `skwir-mermaid-worker` is installed
//! (`skwir_platform::diagram`): a page's diagrams together, once it is
//! read, each kept as its SVG and drawn at the scale it is shown at, in
//! Mermaid's theme for the window's look or in the window's own colors
//! (`reading.diagram_colors`).
use skwir_core::{
    CancelToken,
    inspection::{Block, DiagramLook},
};
use skwir_platform::diagram;

/// Draw the diagrams of `blocks`, colored as `look` says; one that cannot
/// be drawn (no helper, a kind merman does not know, a mistake) stays
/// code.
pub fn draw(blocks: &mut [Block], look: &DiagramLook, cancel: &CancelToken) {
    diagram::draw(blocks, look, cancel);
}
