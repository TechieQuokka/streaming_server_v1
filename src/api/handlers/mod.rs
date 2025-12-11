//! API request handlers.

mod health;
mod search;
mod streaming;
mod videos;

pub use health::*;
pub use search::*;
pub use streaming::*;
pub use videos::*;
