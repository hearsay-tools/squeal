//! Capture the pending engine view before entering the main-store writer.
mod sets;
mod shared;
pub use shared::{Delta, Growth, Shared, load, stamp};

#[cfg(test)]
mod tests;
