use super::*;

/// What `seed_code` reads, on a connection that cannot write. See
/// `lifecycle::beside`.
pub(crate) fn read_code(
    scratch: &Scratch,
    consumer: &Consumer,
    policy: Complexity,
) -> io::Result<()> {
    snapshot(scratch, Side::Code.store(), |db| {
        plan(db, consumer, 0, policy, &[], &mut Budget::ordinary()).map(drop)
    })
}
