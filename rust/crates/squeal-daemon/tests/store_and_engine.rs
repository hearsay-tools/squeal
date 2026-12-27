use squeal_daemon as daemon;
mod common;
mod confirmation;
mod context_confirm;
#[path = "common/disk.rs"]
mod disk;
#[path = "common/engine/mod.rs"]
mod engine;
mod hook_read;
mod hook_view;
mod inventory;
mod journal;
mod kit;
#[path = "common/late.rs"]
mod late;
mod ledger;
mod mixed_flight;
#[path = "common/poll.rs"]
mod poll;
#[path = "results/prove.rs"]
mod prove;
mod published;
#[path = "common/random.rs"]
#[allow(dead_code)] // `in_place` is for the tests of the news.
mod random;
#[path = "common/read.rs"]
mod read;
mod registration;
mod results;
mod scratch;
mod stop_facts;
mod writer;

#[path = "registration/remote.rs"]
mod remote;
