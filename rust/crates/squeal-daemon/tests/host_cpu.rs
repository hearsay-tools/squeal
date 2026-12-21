//! One CPU sample per clone (row 032-375): `squeal_daemon::host_pool::cpu`
//! alone over a fake source, through the real 032-363 driver over private
//! temporary pool directories, and over this process's `/proc`. Nothing reads
//! or writes the live pool.
#![cfg(unix)]

#[path = "host_cpu/common.rs"]
mod common;
#[path = "host_cpu/driver.rs"]
mod driver;
#[path = "host_cpu/proc.rs"]
mod proc;
#[path = "host_cpu/split.rs"]
mod split;
