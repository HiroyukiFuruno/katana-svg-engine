use super::opacity;
use crate::markdown::svg_rasterize::font::{bundled_font_db, rasterizer_options_with_font_db};
use resvg::usvg;

#[test]
fn nested_text_is_discovered_by_the_opacity_support_predicate() -> Result<(), String> {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><g id="outer" opacity="0.5"><g id="nested" transform="translate(1 0)"><rect width="32" height="32"/><text x="2" y="20" font-family="Noto Sans">text</text></g></g></svg>"#;
    let options = rasterizer_options_with_font_db(bundled_font_db());
    let tree = usvg::Tree::from_str(svg, &options).map_err(|error| error.to_string())?;
    let Some(usvg::Node::Group(group)) = tree.node_by_id("outer") else {
        return Err("opacity group fixture missing".to_owned());
    };
    assert!(
        group
            .children()
            .iter()
            .any(|child| matches!(child, usvg::Node::Group(_)))
    );
    assert!(opacity::supports(group));
    Ok(())
}
