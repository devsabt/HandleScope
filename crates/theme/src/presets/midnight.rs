use super::palette;
use crate::{Scheme, Tokens};

pub fn tokens() -> Tokens {
    palette(
        Scheme::Dark,
        [
            0x0b0e1a, 0x131830, 0x252d52, 0xe4e8ff, 0x929bc4, 0x8ea2ff, 0x6fd69a, 0xff8089,
            0xf0c06a,
        ],
    )
}
