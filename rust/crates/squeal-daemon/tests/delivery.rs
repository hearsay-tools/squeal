include!("delivery/rig.rs");

#[path = "delivery/fresh.rs"]
mod fresh;
#[path = "delivery/news.rs"]
mod news;
#[path = "delivery/registration.rs"]
mod registration;
#[path = "delivery/warnings.rs"]
mod warnings;

#[path = "delivery/evidence.rs"]
mod evidence;
use evidence::snapshot_data;
