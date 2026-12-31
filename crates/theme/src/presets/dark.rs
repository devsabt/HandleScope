use super::palette;
use crate::{Scheme, Tokens};

pub fn tokens() -> Tokens {
    palette(
        Scheme::Dark,
        [
            0x0f1216, 0x171b21, 0x262c35, 0xe7eaef, 0x8b94a3, 0x3ecfae, 0x5fd68a, 0xf0746e,
            0xe8b65a,
        ],
    )
}
