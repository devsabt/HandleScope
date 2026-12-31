use super::palette;
use crate::{Scheme, Tokens};

pub fn tokens() -> Tokens {
    palette(
        Scheme::Light,
        [
            0xf7f3ea, 0xfffdf7, 0xe4dccb, 0x2b2620, 0x6b6255, 0x9a4a1c, 0x356b2d, 0xa82f24,
            0x805500,
        ],
    )
}
