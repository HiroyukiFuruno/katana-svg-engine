use katana_svg_engine::markdown::svg_rasterize::GeneratedHtmlTextProvenance;

#[test]
fn release_library_keeps_uninstrumented_markup_unchanged() {
    let mut provenance = GeneratedHtmlTextProvenance::default();
    assert_eq!(provenance.record("<path/>".to_owned()), "<path/>");
    assert_eq!(
        provenance.record("<text>Label</text>".to_owned()),
        "<text>Label</text>"
    );
}

#[cfg(not(target_os = "macos"))]
#[test]
fn release_library_preserves_text_with_attributes_on_non_macos_targets() {
    let mut provenance = GeneratedHtmlTextProvenance::default();
    let markup = "<text x=\"10\" font-family=\"Noto Sans\">Label</text>";
    assert_eq!(provenance.record(markup.to_owned()), markup);
}
