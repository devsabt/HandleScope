use crate::{Color, ColorRole, Density, Typography};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scheme {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tokens {
    pub scheme: Scheme,
    pub background: Color,
    pub surface: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub primary: Color,
    pub accent: Color,
    pub success: Color,
    pub danger: Color,
    pub warning: Color,
    pub radius: u8,
    pub density: Density,
    pub typography: Typography,
}

impl Tokens {
    pub fn color(&self, role: ColorRole) -> Color {
        match role {
            ColorRole::Primary => self.primary,
            ColorRole::Accent => self.accent,
            ColorRole::Background => self.background,
            ColorRole::Surface => self.surface,
            ColorRole::Text => self.text,
            ColorRole::Border => self.border,
        }
    }

    pub(crate) fn set_color(&mut self, role: ColorRole, color: Color) {
        let slot = match role {
            ColorRole::Primary => &mut self.primary,
            ColorRole::Accent => &mut self.accent,
            ColorRole::Background => &mut self.background,
            ColorRole::Surface => &mut self.surface,
            ColorRole::Text => &mut self.text,
            ColorRole::Border => &mut self.border,
        };
        *slot = color;
    }
}
