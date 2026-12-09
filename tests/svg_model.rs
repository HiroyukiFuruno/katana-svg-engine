use katana_svg_engine::{resvg, usvg};
use tiny_skia::{Pixmap, Transform};

#[test]
fn parses_and_rasterizes_a_minimal_svg_model() -> Result<(), Box<dyn std::error::Error>> {
    let source = "<svg xmlns='http://www.w3.org/2000/svg' width='8' height='8'><rect width='8' height='8' fill='red'/></svg>";
    let tree = usvg::Tree::from_str(source, &usvg::Options::default())?;
    let size = tree.size().to_int_size();
    let mut pixmap = Pixmap::new(size.width(), size.height()).ok_or("pixmap allocation failed")?;
    resvg::render(&tree, Transform::identity(), &mut pixmap.as_mut());
    assert!(pixmap.pixels().iter().any(|pixel| pixel.alpha() != 0));
    Ok(())
}

#[test]
fn preserves_the_svg_viewport_model() -> Result<(), Box<dyn std::error::Error>> {
    let source = "<svg xmlns='http://www.w3.org/2000/svg' width='13' height='5'/>";
    let tree = usvg::Tree::from_str(source, &usvg::Options::default())?;
    assert_eq!(tree.size().width(), 13.0);
    assert_eq!(tree.size().height(), 5.0);
    Ok(())
}
