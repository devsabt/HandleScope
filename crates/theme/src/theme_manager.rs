use std::collections::BTreeMap;

use crate::{Color, ColorRole, Density, Scheme, Tokens, Typography, presets};

pub const MAX_RADIUS: u8 = 16;

/// What the person chose. `None` means "use the preset's value".
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Appearance {
    pub preset: String,
    pub colors: BTreeMap<ColorRole, Color>,
    pub font_family: Option<String>,
    pub font_size: Option<u8>,
    pub density: Density,
    pub radius: Option<u8>,
}

/// Lays the person's choices over a preset, keeping values in safe ranges.
pub fn resolve(appearance: &Appearance, system: Scheme) -> Tokens {
    let mut tokens = presets::tokens(&appearance.preset, system);
    for (&role, &color) in &appearance.colors {
        tokens.set_color(role, color);
    }
    let size = appearance.font_size.unwrap_or(tokens.typography.size);
    tokens.typography = Typography {
        family: appearance.font_family.clone(),
        size: size.clamp(Typography::MIN_SIZE, Typography::MAX_SIZE),
    };
    tokens.density = appearance.density;
    tokens.radius = appearance.radius.unwrap_or(tokens.radius).min(MAX_RADIUS);
    tokens
}
