// Test helpers may panic on setup failure.
#![allow(clippy::unwrap_used)]

use handlescout_theme::*;

#[test]
fn every_preset_is_readable() {
    for (id, _) in presets::ALL {
        for system in [Scheme::Dark, Scheme::Light] {
            let t = presets::tokens(id, system);
            for back in [t.background, t.surface] {
                assert!(t.text.contrast(back) >= 4.5, "{id} text");
                for color in [t.muted, t.success, t.danger, t.warning] {
                    assert!(color.contrast(back) >= 4.5, "{id} {color} on {back}");
                }
            }
            assert!(t.primary.readable_text().contrast(t.primary) >= 4.5, "{id}");
        }
    }
}

#[test]
fn choices_override_the_preset_within_limits() {
    let mut appearance = Appearance {
        preset: "light".into(),
        font_size: Some(99),
        radius: Some(99),
        ..Appearance::default()
    };
    let red = Color::parse("#ff0000").unwrap();
    appearance.colors.insert(ColorRole::Primary, red);
    let tokens = resolve(&appearance, Scheme::Dark);
    assert_eq!(tokens.scheme, Scheme::Light);
    assert_eq!(
        (tokens.primary, tokens.radius, tokens.typography.size),
        (red, 16, 22)
    );
}

#[test]
fn stylesheet_has_no_placeholders_and_resists_injection() {
    let appearance = Appearance {
        font_family: Some("x\"; } * { color: red".into()),
        ..Appearance::default()
    };
    let text = css(&resolve(&appearance, Scheme::Light));
    assert!(!text.contains("__"));
    assert!(!text.contains("color: red"));
    assert!(Color::parse("#12345").is_none());
    assert!(Color::parse("red; }").is_none());
}
