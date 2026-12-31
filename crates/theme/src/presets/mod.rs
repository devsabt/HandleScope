mod dark;
mod light;
mod midnight;
mod paper;
mod system;

use crate::{Color, Density, Scheme, Tokens, Typography};

/// Identifier and display name, in menu order.
pub const ALL: [(&str, &str); 5] = [
    ("system", "Follow system"),
    ("dark", "Dark"),
    ("light", "Light"),
    ("paper", "Paper"),
    ("midnight", "Midnight"),
];

/// An unknown identifier follows the system.
pub fn tokens(id: &str, system: Scheme) -> Tokens {
    match id {
        "dark" => dark::tokens(),
        "light" => light::tokens(),
        "paper" => paper::tokens(),
        "midnight" => midnight::tokens(),
        _ => system::tokens(system),
    }
}

fn palette(scheme: Scheme, colors: [u32; 9]) -> Tokens {
    let [bg, surface, border, text, muted, primary, ok, bad, warn] = colors.map(Color::hex);
    Tokens {
        scheme,
        background: bg,
        surface,
        border,
        text,
        muted,
        primary,
        accent: primary,
        success: ok,
        danger: bad,
        warning: warn,
        radius: 8,
        density: Density::default(),
        typography: Typography::default(),
    }
}
