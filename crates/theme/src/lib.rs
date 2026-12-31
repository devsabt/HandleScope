//! Design tokens and CSS generation. Contains no GTK types.

mod colors;
pub mod presets;
mod spacing;
mod styles;
mod theme_manager;
mod tokens;
mod typography;

pub use colors::{Color, ColorRole};
pub use spacing::Density;
pub use styles::css;
pub use theme_manager::{Appearance, resolve};
pub use tokens::{Scheme, Tokens};
pub use typography::Typography;
