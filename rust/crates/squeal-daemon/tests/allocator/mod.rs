#![cfg(feature = "daemon-allocator")]

use squeal_daemon::allocator;

squeal_daemon::install_daemon_allocator!();

#[test]
fn applied_to_the_running_allocator_and_purges_all_arenas() {
    let controls = allocator::controls().unwrap();
    eprintln!("{controls:?}");
    assert_eq!(controls.background_thread, cfg!(target_os = "linux"));
    assert_eq!(controls.dirty_decay_ms, 1000);
    let pages = std::hint::black_box(vec![1u8; 1024 * 1024]);
    drop(pages);
    allocator::purge().unwrap();
}
