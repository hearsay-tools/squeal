"""Reviewer mutation descriptions. Apply exactly one old->new replacement; do not combine."""
MUTATIONS = [
 ("live-key", "rust/crates/squeal-daemon/src/service/cleaner/aging/rules.rs", "WHERE k.key=?3)\"", "WHERE 0 AND k.key=?3)\"", "review1133_two_hundred_random_cap_series"),
 ("main-last-tier", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "for tier in [UNPROTECTED, UNUSED]", "for tier in [UNPROTECTED, UNPROTECTED]", "no_cap_by_default_and_an_impossible_cap_still_keeps_a_live_key"),
 ("selected-row", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "AND EXISTS (SELECT 1 FROM results WHERE rowid=?2 AND key=?3 AND last_used_at=?1)", "AND 1", "review1133_newer_row_and_named_text_guards"),
 ("warmer-row", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "AND NOT EXISTS (SELECT 1 FROM results INDEXED BY results_by_key\n            WHERE key=?3 AND last_used_at>?1)", "AND 1", "review1133_newer_row_and_named_text_guards"),
 ("locked-recheck", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "if !ask.query_row((at, id, key), |r| r.get::<_, bool>(0))?", "if false && !ask.query_row((at, id, key), |r| r.get::<_, bool>(0))?", "a_claim_or_touch_since_selection_prevents_eviction"),
 ("cap-stop", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "if size.query_row([], |r| r.get::<_, i64>(0))? <= cap", "if false && size.query_row([], |r| r.get::<_, i64>(0))? <= cap", "a_whole_set_leaves_by_its_last_use_before_the_newest_main_and_frees_pages"),
 ("batch", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "const BATCH: usize = 32;", "const BATCH: usize = usize::MAX;", "a_busy_page_stops_after_at_most_32_single_row_keys"),
 ("hold", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "rows >= BATCH || Instant::now() >= end", "rows >= BATCH || false && Instant::now() >= end", "review1133_two_hundred_random_cap_series"),
 ("tie-progress", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "WHERE last_used_at=? AND rowid>? ORDER BY", "WHERE last_used_at=? AND rowid>=? ORDER BY", "a_large_timestamp_tie_seeks_past_the_previous_page"),
 ("next-progress", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "WHERE last_used_at>? ORDER BY", "WHERE last_used_at>=? ORDER BY", "review1133_two_hundred_random_cap_series"),
 ("named-text", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "&& !named.contains(&id)", "&& (true || !named.contains(&id))", "review1133_newer_row_and_named_text_guards"),
 ("remaining-text-ref", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "AND NOT EXISTS (SELECT 1 FROM results WHERE failure_id=?1)", "AND 1", "review1133_shared_text_stays_for_another_key"),
 ("vacuum-no-progress", "rust/crates/squeal-daemon/src/service/cleaner/aging/size.rs", "if left >= free", "if false && left >= free", "review1133_nonincremental_vacuum_terminates"),
 ("touch-producer", "rust/crates/squeal-daemon/src/results/dormant.rs", "WHERE key=?2 AND run_id=?3 AND last_used_at<?4", "WHERE key=?2 AND (?3 IS NOT NULL) AND last_used_at<?4", "review1133_adoption_does_not_touch_a_new_producer_at_the_key"),
 ("touch-hour", "rust/crates/squeal-daemon/src/results/dormant.rs", "WHERE key=?2 AND run_id=?3 AND last_used_at<?4", "WHERE key=?2 AND run_id=?3 AND (?4 IS NOT NULL)", "review1133_one_adoption_of_2600_files_and_the_hour_guard"),
]
