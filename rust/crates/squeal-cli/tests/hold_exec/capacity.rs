//! 032-412: local exec permits read the personal settings as stable 0.1.812 does
//! (`loadUserConfig().config.capacity.hostSlots`, no project cap), and a file Rust
//! refuses to read starts no command and leaves no mark or lock (032 D16).
//! 032-420 split these by subject: how each spelling reads, what a refusal
//! leaves, a third command against two stable holders, and a prior hold
//! across a refusal.
mod contention;
mod fixture;
mod prior_hold;
mod refusal;
mod spelling;
