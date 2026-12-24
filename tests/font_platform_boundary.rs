use proc_macro2::{TokenStream, TokenTree};
use syn::{spanned::Spanned, visit::Visit};

const SHARED_FONT_FILES: &[&str] = &[
    "svg_rasterize_text_font_family.rs",
    "svg_rasterize_text_family_runs.rs",
    "svg_rasterize_text_shaping_font_runs.rs",
];

#[test]
fn shared_font_selection_delegates_platform_choices() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/markdown");
    for name in SHARED_FONT_FILES {
        let source = std::fs::read_to_string(root.join(name))?;
        let syntax = syn::parse_file(&source)?;
        assert!(!syntax.items.is_empty(), "empty font module: {name}");
        let lines = violations(&syntax);
        assert!(
            lines.is_empty(),
            "{name}:{lines:?} move OS conditions into PlatformFontStrategy"
        );
    }
    Ok(())
}

fn violations(syntax: &syn::File) -> Vec<usize> {
    let mut visitor = PlatformConditions::default();
    visitor.visit_file(syntax);
    visitor.lines
}

#[derive(Default)]
struct PlatformConditions {
    lines: Vec<usize>,
}

impl PlatformConditions {
    fn check(&mut self, span: proc_macro2::Span, tokens: &TokenStream) {
        if has_platform_condition(tokens.clone()) {
            self.lines.push(span.start().line);
        }
    }
}

impl<'ast> Visit<'ast> for PlatformConditions {
    fn visit_attribute(&mut self, attribute: &'ast syn::Attribute) {
        if let syn::Meta::List(list) = &attribute.meta
            && (list.path.is_ident("cfg") || list.path.is_ident("cfg_attr"))
        {
            self.check(attribute.span(), &list.tokens);
        }
        syn::visit::visit_attribute(self, attribute);
    }

    fn visit_macro(&mut self, expression: &'ast syn::Macro) {
        if expression.path.is_ident("cfg") {
            self.check(expression.span(), &expression.tokens);
        }
        syn::visit::visit_macro(self, expression);
    }
}

fn has_platform_condition(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Group(group) => has_platform_condition(group.stream()),
        TokenTree::Ident(name) => matches!(
            name.to_string().as_str(),
            "target_os" | "target_family" | "target_vendor" | "target_env" | "windows" | "unix"
        ),
        _ => false,
    })
}

#[test]
fn reject_platform_attributes_and_macros() -> syn::Result<()> {
    let source = concat!(
        "#[cfg(all(test, target_os = \"linux\"))] fn first() {}\n",
        "#[cfg_attr(not(windows), inline)] fn second() {}\n",
        "fn third() { if cfg!(target_family = \"unix\") {} }\n",
        "#[cfg(test)] fn platform_independent_test() {}",
    );
    assert_eq!(violations(&syn::parse_file(source)?), [1, 2, 3]);
    Ok(())
}

#[test]
fn platform_condition_scanner_ignores_non_identifier_tokens() {
    let tokens = proc_macro2::TokenStream::from_iter([proc_macro2::TokenTree::Punct(
        proc_macro2::Punct::new('+', proc_macro2::Spacing::Alone),
    )]);
    assert!(!has_platform_condition(tokens));
}

#[test]
fn platform_condition_scanner_ignores_unrelated_identifiers_and_literals() {
    use proc_macro2::{Delimiter, Group, Ident, Literal, Span, TokenStream, TokenTree};
    let tokens = proc_macro2::TokenStream::from_iter([
        TokenTree::Ident(Ident::new("ordinary_identifier", Span::call_site())),
        TokenTree::Group(Group::new(
            Delimiter::Parenthesis,
            TokenStream::from_iter([TokenTree::Literal(Literal::string("target_os"))]),
        )),
    ]);
    assert!(!has_platform_condition(tokens));
}
