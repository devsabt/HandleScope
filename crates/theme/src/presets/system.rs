use crate::{Scheme, Tokens};

/// Follows the operating system with the standard light and dark palettes.
pub fn tokens(scheme: Scheme) -> Tokens {
    match scheme {
        Scheme::Dark => super::dark::tokens(),
        Scheme::Light => super::light::tokens(),
    }
}
