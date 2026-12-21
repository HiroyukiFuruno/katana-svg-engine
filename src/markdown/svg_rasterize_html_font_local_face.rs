use super::{descriptor_name, descriptor_path};
use objc2_core_foundation::CFString;
use objc2_core_text::{CTFont, CTFontOptions};
use std::path::PathBuf;

// 任意導入の書体は、同名のファミリー照合でダウンロードを要求しない。
// CoreTextは未導入でも代替を返すため、PostScript名と実ファイルの両方を照合する。
pub(super) fn path(postscript: &str) -> Option<PathBuf> {
    let name = CFString::from_str(postscript);
    // SAFETY: 正のサイズで変換行列を指定せず、ローカルの書体だけを照会する。
    let font = unsafe {
        CTFont::with_name_and_options(
            &name,
            16.0,
            std::ptr::null(),
            CTFontOptions::PreventAutoActivation,
        )
    };
    // SAFETY: CoreTextが生成した書体から公開の記述子を取得する。
    let descriptor = unsafe { font.font_descriptor() };
    if descriptor_name(&descriptor)? != postscript {
        return None;
    }
    descriptor_path(&descriptor).filter(|file| file.is_file())
}

#[cfg(test)]
mod tests {
    use super::super::resolve_paths;
    use super::path;
    use std::collections::BTreeSet;

    #[test]
    fn local_lookup_rejects_a_substitute_for_an_unavailable_face() {
        assert!(path("Times-Roman").is_some());
        assert!(path("Katana-Test-Missing-Postscript-Name").is_none());
    }

    #[test]
    fn mono_alias_does_not_trigger_a_family_scan_or_hide_other_misses() {
        let expected: BTreeSet<_> = path("Osaka-Mono").into_iter().collect();
        let aliases = BTreeSet::from(["osaka-mono", "Osaka-Mono"]);
        assert_eq!(resolve_paths(&aliases, |_| panic!("family scan")), expected);

        let missing = "katana test unregistered family";
        let requested = BTreeSet::from(["Osaka-Mono", missing]);
        let mut scanned = BTreeSet::new();
        let paths = resolve_paths(&requested, |families| {
            scanned = families.clone();
            BTreeSet::new()
        });
        assert_eq!(scanned, BTreeSet::from([missing]));
        assert_eq!(paths, expected);
    }
}
