use std::sync::Arc;

use super::super::{Color, Paint};
use super::{Tree, parse_model_svg};

const PAINT_TREE_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><defs><linearGradient id="gradient"><stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/></linearGradient><pattern id="pattern" width="2" height="2"><rect width="2" height="2"/></pattern></defs><rect id="gradient-shape" width="5" height="5" fill="url(#gradient)"/><rect id="pattern-shape" x="6" width="5" height="5" fill="url(#pattern)"/></svg>"##;

#[test]
fn paint_equality_uses_shared_gradient_and_pattern_identity() -> Result<(), String> {
    let tree = parse_model_svg(PAINT_TREE_SVG)?;
    let gradient_paint = first_gradient_paint(&tree, "linear gradient missing")?;
    let pattern_paint = first_pattern_paint(&tree, "pattern missing")?;
    let cloned_tree = tree.clone();
    let cloned_gradient = first_gradient_paint(&cloned_tree, "cloned gradient missing")?;
    let cloned_pattern = first_pattern_paint(&cloned_tree, "cloned pattern missing")?;
    let reparsed = parse_model_svg(PAINT_TREE_SVG)?;
    let distinct_gradient = first_gradient_paint(&reparsed, "reparsed gradient missing")?;

    assert_eq!(gradient_paint, cloned_gradient);
    assert_eq!(pattern_paint, cloned_pattern);
    assert_ne!(gradient_paint, distinct_gradient);
    assert_ne!(gradient_paint, pattern_paint);
    Ok(())
}

#[test]
fn solid_svg_paint_equality_uses_the_color_components() {
    let red = Paint::Color(Color::new_rgb(255, 0, 0));
    let same_red = Paint::Color(Color::new_rgb(255, 0, 0));
    let blue = Paint::Color(Color::new_rgb(0, 0, 255));

    assert_eq!(red, same_red);
    assert_ne!(red, blue);
}

fn first_gradient_paint(tree: &Tree, missing: &'static str) -> Result<Paint, String> {
    tree.linear_gradients()
        .first()
        .map(|gradient| Paint::LinearGradient(Arc::clone(gradient)))
        .ok_or_else(|| missing.into())
}

fn first_pattern_paint(tree: &Tree, missing: &'static str) -> Result<Paint, String> {
    tree.patterns()
        .first()
        .map(|pattern| Paint::Pattern(Arc::clone(pattern)))
        .ok_or_else(|| missing.into())
}
