# Base-derived invariants, written before reading candidate changes
Base 9c9420acff5296a5327ab3f65009a4b7ca8085a2.
1. A terminal report supplies evidence only after a full observation begun after that run ended (drive listed/poll ordering, complete refresh and Flight.covered). A later-ended run cannot borrow an earlier look.
2. Each flight retains its own original selection, run identity, producer identity, environment, reads, listings, observed keys and cancellation/crash status. Common disk facts may be shared; one flight's read evidence must not authorize another result.
3. Currentness requires original selected keys and current producer/environment. Every completed write is fenced against disk/environment/config movement; a slow writer does not make an old observation current. Exact reversal does not bypass recorded withdrawals.
4. Runtime-created inputs and formerly absent names are judged per run, including files the test writes itself. New evidence cannot silently migrate between flights.
5. Scheduler slots may be refilled before result saving, but unfinished saves remain distinct obligations; exact commit/ack releases a flight and its logs. Stop, death or branch takeover must recover pending work without inheriting uncommitted currentness.
6. Failures are actionable as soon as the base would publish them. Named waits, edits, hooks, stop, idle and exhaustion must not leave terminal flights indefinitely held.
7. Restarts may repeat lost unsaved work; they may not pretend it was saved or lose the demand. Unsaved report memory needs a bounded admission rule, including the slot-refill path.
