#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod arena;
mod bots;
mod brain;
mod mode;
mod rival;

pub use arena::Arena;
pub use bots::Bots;
pub use brain::{Brain, Keys, View};
pub use mode::Mode;
