use super::{Document, NodeKind, TextEdge, parse_svg_text_element, trim_node_edge};

#[test]
fn trimming_a_non_text_node_preserves_its_element() -> Result<(), String> {
    let source =
        r#"<svg xmlns="http://www.w3.org/2000/svg"><rect id="box" width="8" height="4"/></svg>"#;
    let xml = roxmltree::Document::parse(source).map_err(|error| error.to_string())?;
    let mut document = Document::parse_tree(&xml, None).map_err(|error| error.to_string())?;
    let id = document.element_by_id("box").ok_or("rect missing")?.id;
    for edge in [TextEdge::First, TextEdge::Last] {
        trim_node_edge(&mut document, id, edge);
        assert_eq!(
            document.element_by_id("box").ok_or("rect disappeared")?.id,
            id
        );
    }
    Ok(())
}

#[test]
fn nested_svg_text_propagates_the_document_node_limit() -> Result<(), String> {
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg"><g xml:space="preserve"><text id="label"><tspan>A</tspan></text></g></svg>"#;
    let xml = roxmltree::Document::parse(source).map_err(|error| error.to_string())?;
    let mut document = Document::parse_tree(&xml, None).map_err(|error| error.to_string())?;
    let parent = document
        .element_by_id("label")
        .ok_or("text node missing")?
        .id;
    let input = xml
        .descendants()
        .find(|node| node.has_tag_name("text"))
        .ok_or("text input missing")?;
    let stylesheet = simplecss::StyleSheet::default();
    while document.nodes.len() <= 1_000_000 {
        document.append(parent, NodeKind::Root);
    }

    assert!(matches!(
        parse_svg_text_element(input, parent, &stylesheet, &mut document),
        Err(roxmltree::Error::NodesLimitReached)
    ));
    Ok(())
}
