use super::*;

pub(super) struct Lifetime {
    start: Instant,
    last: Instant,
}
impl Lifetime {
    pub fn new(start: Instant) -> Self {
        Self { start, last: start }
    }
    pub fn expired(&mut self, now: Instant, busy: bool, waiting: bool) -> bool {
        if busy || waiting {
            self.last = now;
        }
        now.duration_since(self.last) >= Duration::from_secs(600)
            || now.duration_since(self.start) >= Duration::from_secs(3 * 3600)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inactivity_counts_from_last_waiter_or_request_and_has_a_hard_limit() {
        let start = Instant::now();
        let at = |s| start + Duration::from_secs(s);
        let mut ttl = Lifetime::new(start);
        assert!(!ttl.expired(at(599), false, false));
        assert!(!ttl.expired(at(600), false, true));
        assert!(!ttl.expired(at(1200), true, false));
        assert!(!ttl.expired(at(1799), false, false));
        assert!(ttl.expired(at(1800), false, false));
        assert!(!ttl.expired(at(10799), true, true));
        assert!(ttl.expired(at(10800), true, true));
    }
}
