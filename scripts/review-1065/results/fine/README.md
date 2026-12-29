# Fine-loop evidence for row 032-1065

Run: https://github.com/hearsay-tools/squeal/actions/runs/52453944948
Probe commit: `0bdee1985cf000a21b10367f061398988ffccf6b`.
Clean runtime commits: base `a58efe197f109949032062a27017e76e77d1c553`, head `109402171c2912ac02af4cdb435df2ff30d4a064`.

53 case jobs passed. Supplemental pytest C/restarted stopped on its first oracle timeout: base 3 trials passed; head 3 passed and one unverified comparison. That head trial delivered PASS in 2,198 ms and status exited 0; plain Docker oracle exceeded its 30-second budget, returned no exit code and no output. It was not retried. Its later survivor scan was not reached. Original full 10-pair evidence remains under `../original/`.

The CSV contains 677 base and 678 head records, plus 53 separate diagnostic trials. One record has `ok=False`. The heading audit covers 1,408 recorded trials; 1,407 completed all assertions. A missing diagnostic is reported numerically as 0 by the summary script: pytest C/restarted has no counter trial, so this is unavailable rather than an observed zero hit.

`ms` is the first changed-check hook timestamp minus edit time, not store-current time. Empty timings are expected silence for A/undo and C/consent. Every second-break cell completed 30 AB/BA pairs. Other A cells completed 14 pairs and B/C completed 10 pairs except the partial supplemental restart cell. C alternates container change before/after edit. All 252 B trials include a 5-second survivor recheck. Logs and machine paths are deliberately excluded; JSON errors retain only their first line.
