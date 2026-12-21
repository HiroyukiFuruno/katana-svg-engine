use super::{Mode, browser_reference_tests, compare, parse_source, render};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{ImageFormat, RgbImage};
use std::{io::Cursor, path::Path};
use tiny_skia::Pixmap;

const PIXELS: usize = 64 * 64 * 3;
const LEGACY: &[u8; PIXELS] =
    include_bytes!("../tests/svg-engine-fixtures/derived/image-resvg.rgb");
const BROWSER: &[u8; PIXELS] =
    include_bytes!("../tests/svg-engine-fixtures/derived/image-libjpeg.rgb");
const JPEG: &[u8] =
    include_bytes!("../tests/svg-engine-fixtures/upstream/resvg/tests/resources/image.jpg");
const CASES: [&str; 9] = [
    "embedded-jpeg-without-mime.svg",
    "embedded-jpeg-as-image-jpg.svg",
    "embedded-jpeg-as-image-jpeg.svg",
    "external-jpeg.svg",
    "float-size.svg",
    "no-height.svg",
    "no-width.svg",
    "no-width-and-height.svg",
    "width-and-height-set-to-auto.svg",
];

pub(super) fn is_member(path: &Path) -> bool {
    path.parent()
        .is_some_and(|p| p.ends_with("structure/image"))
        && path
            .file_name()
            .and_then(|p| p.to_str())
            .is_some_and(|name| CASES.contains(&name))
}

pub(super) fn verify(input: &Path) -> Result<(), String> {
    let svg = std::fs::read_to_string(input).map_err(|e| e.to_string())?;
    let original = render(&parse_source(input, svg.as_bytes())?, Mode::Normal)?;
    let reference = std::fs::read(browser_reference_tests::reference_png_path(input)?)
        .map_err(|e| e.to_string())?;
    // 上流PNGが使った旧復号色でも、元の配置・補間・透過を従来の全画素検査にかける。
    let historical = render_control(input, &svg, LEGACY)?;
    assert_eq!(
        compare::pixel_differences(&historical, &reference)?,
        0,
        "{}",
        input.display()
    );
    // 実際のJPEG描画はChromeとlibjpeg-turboで一致した独立のRGBを使う対照と完全一致させる。
    let expected = render_control(input, &svg, BROWSER)?;
    assert_eq!(original.width(), expected.width());
    assert_eq!(original.height(), expected.height());
    assert!(
        original.data() == expected.data(),
        "JPEG pixels: {}",
        input.display()
    );
    assert!(
        historical.data() != expected.data(),
        "JPEG not rendered: {}",
        input.display()
    );
    Ok(())
}

fn render_control(path: &Path, svg: &str, samples: &[u8; PIXELS]) -> Result<Pixmap, String> {
    let (prefix, value) = svg.split_once("xlink:href=\"").ok_or("missing image")?;
    let (href, suffix) = value.split_once('"').ok_or("missing image end")?;
    if href != "../../../resources/image.jpg" {
        let (_, encoded) = href
            .split_once(";base64,")
            .ok_or("unexpected JPEG source")?;
        let decoded = STANDARD
            .decode(encoded.split_whitespace().collect::<String>())
            .map_err(|e| e.to_string())?;
        if decoded != JPEG {
            return Err("embedded JPEG differs from the external image".into());
        }
    }
    let mut png = Cursor::new(Vec::new());
    RgbImage::from_raw(64, 64, samples.to_vec())
        .ok_or("invalid fixture dimensions")?
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let data = STANDARD.encode(png.into_inner());
    let control = format!("{prefix}xlink:href=\"data:image/png;base64,{data}\"{suffix}");
    render(&parse_source(path, control.as_bytes())?, Mode::Normal)
}

#[test]
fn decoder_inputs_match_the_two_independent_captures() {
    let hash = super::inventory::hex_digest;
    assert_eq!(
        hash(JPEG),
        "408614bd6030ab28a4de26383ac2aa6818d63a39d0fbc5494e493903810e81d6"
    );
    assert_eq!(
        hash(LEGACY),
        "4b2dddec527ed67441123b27bdc2bda1e23470ff1161ca902da4ab81984f529e"
    );
    assert_eq!(
        hash(BROWSER),
        "047d35a0e29320e7c702261f84255295ecd87f7128bf6acc2d773723dc2fed05"
    );
    assert_eq!(
        LEGACY
            .as_chunks::<3>()
            .0
            .iter()
            .zip(BROWSER.as_chunks::<3>().0)
            .filter(|(a, b)| a != b)
            .count(),
        90
    );
}
