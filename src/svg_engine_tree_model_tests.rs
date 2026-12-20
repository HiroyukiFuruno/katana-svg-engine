use super::super::{Options, Tree};
use super::{Group, Node, Rect, Text, TextRendering, Transform, WritingMode};

const NODE_TREE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><g id="container" transform="translate(5 7)"><rect id="shape" x="0" y="0" width="2" height="3" transform="translate(2 3)"/><image id="raster" x="0" y="0" width="1" height="1" transform="translate(2 3)" href="data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAf8AOw=="/></g></svg>"#;
const GROUP_TRANSLATION: (f32, f32) = (5.0, 7.0);
const NODE_TRANSLATION: (f32, f32) = (7.0, 10.0);
const TEXT_TRANSLATION: (f32, f32) = (11.0, 13.0);
const MODEL_ORIGIN: (f32, f32) = (0.0, 0.0);
const EMPTY_TEXT_BOUNDS: (f32, f32, f32, f32) = (0.0, 0.0, 0.0, 0.0);

#[test]
fn tree_node_lookup_and_absolute_transforms_follow_svg_ancestors() -> Result<(), String> {
    let tree = parse_model_svg(NODE_TREE_SVG)?;
    assert!(tree.node_by_id("").is_none());

    let group = tree.node_by_id("container").ok_or("group node missing")?;
    assert_node_identity_and_transform(group, "container", GROUP_TRANSLATION);
    let Node::Group(group) = group else {
        return Err("group ID resolved to another node".into());
    };
    assert_transform_origin(group.abs_transform(), GROUP_TRANSLATION);

    let path = tree.node_by_id("shape").ok_or("path node missing")?;
    assert_node_identity_and_transform(path, "shape", NODE_TRANSLATION);

    assert_svg_image_group(&tree)?;
    let node = text_node(
        "label",
        Transform::from_translate(TEXT_TRANSLATION.0, TEXT_TRANSLATION.1),
    )?;
    assert_node_identity_and_transform(&node, "label", TEXT_TRANSLATION);
    Ok(())
}

#[test]
fn svg_image_layer_bounds_match_transformed_image_bounds() -> Result<(), String> {
    let tree = parse_model_svg(NODE_TREE_SVG)?;
    let Some(Node::Group(image_group)) = tree.node_by_id("raster") else {
        return Err("fixture image group missing".to_owned());
    };
    let image = image_group
        .children()
        .first()
        .ok_or("fixture image missing")?;
    assert!(matches!(image, Node::Image(_)));
    let bounds = image
        .abs_layer_bounding_box()
        .ok_or("image layer bounds missing")?;

    assert_eq!(bounds.x(), NODE_TRANSLATION.0);
    assert_eq!(bounds.y(), NODE_TRANSLATION.1);
    assert_eq!(bounds.width(), 1.0);
    assert_eq!(bounds.height(), 1.0);
    Ok(())
}

fn parse_model_svg(source: &str) -> Result<Tree, String> {
    Tree::from_str(source, &Options::default()).map_err(|error| error.to_string())
}

fn assert_transform_origin(transform: Transform, expected: (f32, f32)) {
    let mut origin = super::super::tiny_skia_path::Point::from_xy(MODEL_ORIGIN.0, MODEL_ORIGIN.1);
    transform.map_point(&mut origin);
    assert_eq!(origin.x, expected.0);
    assert_eq!(origin.y, expected.1);
}

fn assert_node_identity_and_transform(
    node: &Node,
    expected_id: &str,
    expected_transform: (f32, f32),
) {
    assert_eq!(node.id(), expected_id);
    assert_transform_origin(node.abs_transform(), expected_transform);
}

fn assert_svg_image_group(tree: &Tree) -> Result<(), String> {
    let image_node = tree.node_by_id("raster").ok_or("image node missing")?;
    assert_node_identity_and_transform(image_node, "raster", NODE_TRANSLATION);
    let Node::Group(image_group) = image_node else {
        return Err("image ID resolved to another node".into());
    };
    assert_transform_origin(image_group.abs_transform(), NODE_TRANSLATION);
    let image_node = image_group.children.first().ok_or("image child missing")?;
    let Node::Image(image) = image_node else {
        return Err("image group child is not an image".into());
    };
    assert_eq!(image.id(), "");
    assert_transform_origin(image.abs_transform(), NODE_TRANSLATION);
    Ok(())
}

fn text_node(id: &str, abs_transform: Transform) -> Result<Node, String> {
    let empty_rect = Rect::from_xywh(
        EMPTY_TEXT_BOUNDS.0,
        EMPTY_TEXT_BOUNDS.1,
        EMPTY_TEXT_BOUNDS.2,
        EMPTY_TEXT_BOUNDS.3,
    )
    .ok_or("empty text bounds invalid")?;
    let text = Text {
        id: id.to_owned(),
        rendering_mode: TextRendering::OptimizeLegibility,
        dx: Vec::new(),
        dy: Vec::new(),
        rotate: Vec::new(),
        writing_mode: WritingMode::LeftToRight,
        chunks: Vec::new(),
        abs_transform,
        bounding_box: empty_rect,
        abs_bounding_box: empty_rect,
        stroke_bounding_box: empty_rect,
        abs_stroke_bounding_box: empty_rect,
        flattened: Box::new(Group::empty()),
        layouted: Vec::new(),
    };
    Ok(Node::Text(Box::new(text)))
}

#[path = "svg_engine_tree_filter_model_tests.rs"]
mod filter_model_tests;
#[path = "svg_engine_tree_image_model_tests.rs"]
mod image_model_tests;
#[path = "svg_engine_tree_nested_inventory_tests.rs"]
mod nested_inventory_tests;
#[path = "svg_engine_tree_paint_identity_tests.rs"]
mod paint_identity_tests;
#[path = "svg_engine_tree_value_tests.rs"]
mod value_tests;
