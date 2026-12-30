//! One independent provider per platform.

mod common;
mod github;
mod instagram;
mod linkedin;
mod x;
mod youtube;

pub use github::GitHubProvider;
pub use instagram::{InstagramCredentials, InstagramProvider};
pub use linkedin::LinkedInProvider;
pub use x::XProvider;
pub use youtube::YouTubeProvider;
