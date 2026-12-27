//! 032-521: one read refused because its evidence moved: a publication, or a
//! run that started or ended. Nothing was offered or written, so a new read
//! cannot repeat or replay a message.
use super::*;
use crate::service::unavailable;
use std::time::Duration;

/// After an edit the engine publishes several times within half a second. With
/// five, Stops ended without an answer with a second left (032-917).
const READS: u32 = 7;
const PAUSE: Duration = Duration::from_millis(10);
/// Kept for the offer, the host's output and its vote. A message printed
/// without a settled vote would be told again at the next batch.
pub(super) const ROOM: Duration = Duration::from_millis(300);

/// Why one read ended without a presentation.
pub(super) struct Miss {
    pub refusal: Refusal,
    /// Only the evidence: not the owner, the turn, the debt or the clock.
    pub moved: bool,
}
impl From<Refusal> for Miss {
    fn from(refusal: Refusal) -> Self {
        Self {
            refusal,
            moved: false,
        }
    }
}
/// For a caller that reads once.
impl From<Miss> for Refusal {
    fn from(miss: Miss) -> Self {
        miss.refusal
    }
}
impl Miss {
    pub fn read(error: std::io::Error) -> Self {
        Self {
            moved: hook_read::moved(&error),
            refusal: unavailable(error),
        }
    }
    /// News does not wait for an edit that is not published yet. Its hook tells
    /// what is recorded instead (`ordinary::read`, 032-1044).
    pub fn news(error: std::io::Error) -> Self {
        Self {
            moved: hook_read::published(&error),
            refusal: unavailable(error),
        }
    }
}

/// Waits before read `reads + 1`, or returns the refusal of the last one,
/// which started at `began`.
pub(super) fn again(ctx: &Live<'_>, miss: Miss, reads: u32, began: Instant) -> Result<()> {
    again_after(ctx, miss, reads, began.elapsed())
}

/// For a caller whose next read ends in time by itself (`until`). The last one
/// can have waited for an engine that just started, and that wait is over: its
/// time says nothing about the next read (032-996).
pub(super) fn again_until(ctx: &Live<'_>, miss: Miss, reads: u32) -> Result<()> {
    again_after(ctx, miss, reads, Duration::ZERO)
}

/// The end of read `reads`: all but the first leave the room for the vote.
pub(super) fn until(ctx: &Live<'_>, reads: u32) -> Instant {
    match reads {
        1 => ctx.deadline,
        _ => ctx.deadline.checked_sub(ROOM).unwrap_or(ctx.deadline),
    }
}

fn again_after(ctx: &Live<'_>, miss: Miss, reads: u32, took: Duration) -> Result<()> {
    let left = ctx.deadline.saturating_duration_since(Instant::now());
    let pause = (miss.moved)
        .then(|| pause(reads, took, left))
        .flatten()
        .ok_or(miss.refusal)?;
    std::thread::sleep(pause);
    ctx.recheck()
}

/// The pause before another read, None to keep the refusal. `reads` counts
/// those made, `took` is the last one's time: the next must fit as well.
fn pause(reads: u32, took: Duration, left: Duration) -> Option<Duration> {
    if reads >= READS {
        return None;
    }
    // A peer that keeps publishing gets a longer gap each time.
    let pause = PAUSE * (1 << (reads - 1));
    (pause + took + ROOM < left).then_some(pause)
}

#[test]
fn rereads_are_few_spaced_and_leave_room_for_the_vote() {
    let ms = Duration::from_millis;
    let gaps = (1..=7).map(|n| pause(n, ms(20), ms(1800)));
    let expected = [10, 20, 40, 80, 160, 320].map(|n| Some(ms(n)));
    assert!(gaps.eq(expected.into_iter().chain([None])));
    assert_eq!(pause(1, ms(20), ms(331)), Some(ms(10)));
    assert_eq!(pause(1, ms(20), ms(330)), None);
    assert_eq!(pause(1, ms(800), ms(1000)), None);
}
