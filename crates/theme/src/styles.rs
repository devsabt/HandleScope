use crate::Tokens;

const BASE: &str = include_str!("base.css");

/// The whole application stylesheet for a set of tokens.
pub fn css(t: &Tokens) -> String {
    let colors = [
        ("bg", t.background),
        ("surface", t.surface),
        ("border", t.border),
        ("text", t.text),
        ("muted", t.muted),
        ("primary", t.primary),
        ("on_primary", t.primary.readable_text()),
        ("accent", t.accent),
        ("on_accent", t.accent.readable_text()),
        ("good", t.success),
        ("bad", t.danger),
        ("warn", t.warning),
    ];
    let definitions: String = colors
        .iter()
        .map(|(name, color)| format!("@define-color {name} {color};\n"))
        .collect();
    let (padding, control) = t.density.metrics();
    let body = BASE
        .replace("__FONT__", &t.typography.css_family())
        .replace("__SIZE__", &t.typography.size.to_string())
        .replace("__RADIUS__", &t.radius.to_string())
        .replace("__PADDING__", &padding.to_string())
        .replace("__CONTROL__", &control.to_string());
    definitions + &body
}
