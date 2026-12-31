use super::palette;
use crate::{Scheme, Tokens};

pub fn tokens() -> Tokens {
    palette(
        Scheme::Light,
        [
            0xf6f7f9, 0xffffff, 0xdde1e7, 0x171b21, 0x5a6472, 0x0b7a64, 0x1a7a3c, 0xb3261e,
            0x8a5a00,
        ],
    )
}
