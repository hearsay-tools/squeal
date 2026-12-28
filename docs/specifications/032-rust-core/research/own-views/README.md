# 032-1110. Reusing verified directory views

[Ubuntu run 52402978981](https://github.com/hearsay-tools/squeal/actions/runs/52402978981), `99b90f77eb`. Same [edits and method](../own-speed/phases.md). Sequential on each machine in order SLH, LHS, HSL by round. S = stable `squeal--v0.1.812` tag bundle from 52332466016. L = line247 `04970604be` using `22fc265b72` build 52389925666 (only diff is 28 lines in `squeal-scheduler/tests/backlog_cancellation.rs`). H = `d6c06360b2`, build 52401983276. Both predate the separate same-byte hint repair. Clocks only in disposable copies. [Edit rows](phases.csv), [each measured look](looks.csv), [groups](groups.csv), [intervals](windows.csv). Raw clocks, reports and hook samples in run artifacts. CSV `new` = H.

## Edit to first hook verdict

Seconds, median / worst. H/S is the ratio of medians. Delta is median paired H minus L. Waiting = pending plus unknown including running, range S/L/H. 13 = `parts.ts`, 67 = `output.ts`, few = `lookup.ts`, one = `pnpm.test.ts` itself. Measures the named assertion, not all readers finishing. All 300 recorded single edits overlapped an open background group and agreed with independent plain Vitest. Warm right 7 was cancelled at the 60-minute job limit in the measurement step. It did not publish an artifact. One paired round lost for both 67 and one, all three versions. All other rounds counted. Separate named status after a small group saved: 79/100 S, 100/100 L, 100/100 H answered within the window, all correct. Status is an upper bound and the extra reader can perturb timings.

| Store and case | n each | S | L | H | H/S | Delta | Waiting S/L/H |
|---|---:|---:|---:|---:|---:|---:|---|
| warm 13 break | 10 | 4.681/5.929 | 6.074/8.789 | 5.330/8.400 | 1.139 | -0.484 | 217-220/224-224/223-224 |
| warm 13 fix | 10 | 4.857/6.333 | 5.752/6.713 | 5.021/5.806 | 1.034 | -0.808 | 208-212/212-217/212-217 |
| warm 67 break | 9 | 4.491/6.518 | 5.512/8.333 | 4.514/6.253 | 1.005 | -0.476 | 221-221/221-224/221-224 |
| warm 67 fix | 9 | 4.317/6.474 | 6.438/7.414 | 5.758/6.311 | 1.334 | -0.655 | 255-257/252-256/158-254 |
| warm few break | 10 | 5.022/6.267 | 5.506/8.482 | 5.284/6.847 | 1.052 | -0.490 | 221-221/144-224/220-224 |
| warm few fix | 10 | 4.994/6.839 | 5.437/6.799 | 4.699/7.128 | 0.941 | -0.517 | 221-221/224-224/223-224 |
| warm one break | 9 | 2.904/4.959 | 4.249/6.823 | 4.237/5.029 | 1.459 | -0.480 | 237-244/251-255/251-254 |
| warm one fix | 9 | 2.752/6.904 | 4.496/17.543 | 4.737/21.243 | 1.721 | +0.241 | 83-219/193-222/200-225 |
| fresh 13 break | 3 | 8.672/9.209 | 10.099/12.832 | 10.103/12.288 | 1.165 | -0.037 | 2862-2875/2896-2902/2897-2904 |
| fresh 13 fix | 3 | 5.898/7.372 | 3.907/4.583 | 3.541/4.572 | 0.600 | -0.108 | 2846-2861/2883-2890/2888-2892 |
| fresh 67 break | 3 | 7.297/10.479 | 10.040/13.810 | 10.033/13.809 | 1.375 | -0.001 | 2956-2956/2956-2956/2956-2956 |
| fresh 67 fix | 3 | 5.513/7.464 | 5.472/6.638 | 5.475/7.145 | 0.993 | +0.507 | 2896-2903/2891-2897/2890-2896 |
| fresh few break | 3 | 4.473/6.739 | 3.253/3.809 | 3.258/3.785 | 0.728 | +0.005 | 2956-2956/2956-2956/2956-2956 |
| fresh few fix | 3 | 7.087/7.130 | 3.402/3.854 | 2.827/3.319 | 0.399 | -0.505 | 2897-2906/2897-2903/2897-2905 |
| fresh one break | 3 | 2.137/5.086 | 2.775/3.951 | 3.511/4.416 | 1.643 | +0.465 | 2860-2875/2889-2897/2889-2896 |
| fresh one fix | 3 | 12.566/21.016 | 3.372/3.829 | 2.691/3.829 | 0.214 | -0.604 | 2844-2866/2882-2894/2883-2895 |

**Above 1.1 times stable:** warm 13 break, 67 fix, one break and one fix. Fresh 13, 67 and one breaks. The pooled warm median moved from 5.425 s to 5.025 s, 1.121 times stable (4.482 s). That misses the 1.1 target by 95 ms. The pooled fresh median moved from 3.881 s to 3.807 s against stable 6.812 s. Fresh had few known views to reuse. The small fresh sample and unequal warm case counts matter when comparing pooled medians.

## Medians by phase

Seconds S/L/H from write through request. Then durations: Vitest, Vitest end to saved, saved to hook. Last four columns are milliseconds **L/H** summed within each edit before taking medians: first complete tree observation, all intervening ones, last one before request, all after Vitest until saved. The first can overlap cancellation. Look spans `tree` through `declared_end` (`listing/mod.rs:246-423`), not the verification tail or writer. A narrow hint can use this code too. `reconcile` in looks.csv is the incoming full flag, not proof of actual breadth. Medians do not add.

| Case | n S/L/H | Hook | H/S | Cut | Owner back | Request | Vitest | Save | To hook | First | Between | Fence | Post |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| warm all | 76/76/76 | 4.482/5.425/5.025 | 1.121 | 0.591/0.061/0.06 | 1.331/1.083/0.833 | 2.708/3.438/3.074 | 0.808/0.56/0.605 | 0.095/0.64/0.505 | 0.85/0.41/0.523 | 799.5/532.0 | 471.0/353.5 | 455.0/336.0 | 470.5/342.0 |
| warm 13 break | 10/10/10 | 4.681/6.074/5.33 | 1.139 | 0.642/0.067/0.066 | 1.019/1.014/0.734 | 2.699/3.748/3.221 | 0.942/1.302/1.357 | 0.092/0.709/0.56 | 0.984/0.272/0.359 | 849.5/613.0 | 538.0/376.5 | 517.0/374.0 | 522.0/365.5 |
| warm 13 fix | 10/10/10 | 4.857/5.752/5.021 | 1.034 | 0.653/0.061/0.069 | 2.095/0.948/0.804 | 3.107/3.592/2.955 | 0.921/0.839/0.824 | 0.085/0.692/0.532 | 0.818/0.457/0.408 | 717.0/499.5 | 511.5/381.5 | 491.0/369.0 | 498.5/362.0 |
| warm 67 break | 9/9/9 | 4.491/5.512/4.514 | 1.005 | 0.616/0.046/0.05 | 0.919/1.039/0.816 | 2.71/3.355/2.876 | 0.854/0.854/0.835 | 0.093/0.596/0.502 | 0.887/0.359/0.498 | 841/569 | 421/315 | 418/313 | 402/305 |
| warm 67 fix | 9/9/9 | 4.317/6.438/5.758 | 1.334 | 0.564/0.08/0.048 | 1.082/1.073/0.64 | 2.639/3.523/3.362 | 0.826/1.171/1.188 | 0.086/0.653/0.576 | 0.747/0.319/0.336 | 582/413 | 487/331 | 425/312 | 474/379 |
| warm few break | 10/10/10 | 5.022/5.506/5.284 | 1.052 | 0.673/0.079/0.071 | 1.344/1.018/0.95 | 3.021/3.681/3.495 | 0.906/0.155/0.148 | 0.104/0.695/0.562 | 0.889/0.713/0.562 | 804.0/604.0 | 508.5/402.5 | 504.0/362.0 | 507.0/365.5 |
| warm few fix | 10/10/10 | 4.994/5.437/4.699 | 0.941 | 0.667/0.068/0.075 | 2.211/1.151/0.768 | 3.252/3.553/2.933 | 0.819/0.148/0.142 | 0.088/0.679/0.54 | 0.794/0.677/0.606 | 933.0/507.5 | 507.5/392.0 | 506.0/376.0 | 507.0/373.5 |
| warm one break | 9/9/9 | 2.904/4.249/4.237 | 1.459 | 0.375/0.048/0.069 | 0.787/0.788/0.93 | 1.35/3.097/3.016 | 0.575/0.153/0.11 | 0.12/0.587/0.474 | 0.873/0.447/0.503 | 676/528 | 447/331 | 429/308 | 419/316 |
| warm one fix | 9/9/9 | 2.752/4.496/4.737 | 1.721 | 0.491/0.06/0.073 | 1.414/1.766/1.569 | 1.576/3.508/3.456 | 0.396/0.154/0.152 | 0.09/0.562/0.433 | 0.783/0.281/0.761 | 842/475 | 490/379 | 429/305 | 419/292 |
| fresh all | 24/24/24 | 6.812/3.881/3.807 | 0.559 | 0.56/0.103/0.103 | 1.668/0.627/0.626 | 2.78/2.173/2.256 | 1.422/0.193/0.193 | 0.154/0.571/0.567 | 0.609/0.393/0.309 | 327.5/330.0 | 359.0/370.0 | 299.5/286.5 | 383.0/379.0 |
| fresh 13 break | 3/3/3 | 8.672/10.099/10.103 | 1.165 | 1.005/0.104/0.102 | 1.548/0.42/0.438 | 2.382/2.137/2.074 | 5.311/5.105/5.151 | 0.152/2.543/2.573 | 0.646/0.298/0.206 | 312/332 | 393/380 | 292/265 | 1445/1439 |
| fresh 13 fix | 3/3/3 | 5.898/3.907/3.541 | 0.6 | 0.893/0.068/0.085 | 1.32/1.076/0.834 | 3.62/2.701/2.217 | 1.124/0.274/0.29 | 0.157/0.4/0.412 | 0.723/0.614/0.43 | 469/469 | 396/389 | 268/267 | 270/283 |
| fresh 67 break | 3/3/3 | 7.297/10.04/10.033 | 1.375 | 0.499/0.103/0.105 | 2.209/0.437/0.42 | 3.326/1.852/1.772 | 2.671/4.972/5.089 | 0.646/3.124/3.072 | 0.562/0.354/0.457 | 333/311 | 310/308 | 332/305 | 1705/1715 |
| fresh 67 fix | 3/3/3 | 5.513/5.472/5.475 | 0.993 | 0.658/0.061/0.071 | 2.302/0.647/0.81 | 4.041/2.42/3.044 | 1.37/0.929/0.906 | 0.094/1.686/1.68 | 0.511/0.299/0.276 | 450/446 | 346/543 | 325/325 | 973/988 |
| fresh few break | 3/3/3 | 4.473/3.253/3.258 | 0.728 | 0.398/0.104/0.104 | 1.638/1.176/1.179 | 2.348/2.338/2.326 | 1.235/0.163/0.186 | 0.086/0.404/0.429 | 0.603/0.241/0.185 | 353/328 | 256/262 | 262/267 | 264/272 |
| fresh few fix | 3/3/3 | 7.087/3.402/2.827 | 0.399 | 0.747/0.105/0.105 | 2.623/0.7/0.407 | 4.527/2.098/1.898 | 1.458/0.149/0.149 | 0.194/0.389/0.395 | 0.454/0.597/0.292 | 210/213 | 389/316 | 266/268 | 267/265 |
| fresh one break | 3/3/3 | 2.137/2.775/3.511 | 1.643 | 0.325/0.105/0.104 | 0.587/0.429/0.664 | 0.725/1.965/2.294 | 0.877/0.115/0.114 | 0.077/0.454/0.472 | 0.492/0.354/0.512 | 323/373 | 343/480 | 307/320 | 312/325 |
| fresh one fix | 3/3/3 | 12.566/3.372/2.691 | 0.214 | 0.275/0.104/0.104 | 0.456/0.418/0.316 | 2.449/2.03/1.91 | 9.425/0.121/0.106 | 0.193/0.458/0.424 | 0.62/0.637/0.195 | 255/212 | 324/321 | 315/310 | 313/307 |

### What changed

Paths below are relative to `rust/crates/squeal-engine/src/` at H unless specified. The file walk already has a stamp for many parents. Compare the last acknowledged digest only with a fresh stat from this walk. Use the same device, inode, mtime and ctime, old enough at both observations. The no-follow verification after staging still checks every parent (`listing/inspect.rs:68-78,402-428`, `listing/views.rs:39-58`, `listing/mod.rs:417-419,445-449,519-522`). Read on loss, rearm, moving reads, unsafe clocks, unknowns, links, nested repositories, or a missing parent proof. Read actual children for recursive walks even on a hit (`listing/trees.rs:231-274`). No persisted cache. Stable does not trust watcher silence either: after row 023-76 it re-reads all hashed directories, including tracked ones with ignored siblings (`squeal--v0.1.812:src/core/keys/observed.ts:241-248,265-271,334-339`).

### A long warm one fix

H round 9 took 21.243 s. This edits the test file itself, not necessarily a one-file batch. The cut was sent at 0.102 s. The owner was back at 4.720 s. Keying 2,956 entries twice took 1.536 and 1.531 s. From publication at 8.817 to the next full look at 16.823 s the trace has an 8.006 s gap. It does not show why. The 126-file cancelled group saved at 17.927 s. The four-file request including the edit followed at 18.044 s, Vitest ended at 19.610, and the result saved at 20.453 s. This outlier is not explained by directory reads or a late hint cut.

### Discovery fence costs

Median milliseconds, including the first membership call but excluding the final parent verification. Components are timed separately and medians do not add. Counts are medians, not durations.

| Operation | Warm L | Warm H | Fresh L | Fresh H |
|---|---:|---:|---:|---:|
| Git membership | 113.5 | 113.5 | 120.5 | 114.0 |
| Select | 6.0 | 6.0 | 5.0 | 4.5 |
| Prepare ignore | 60.0 | 62.5 | 59.0 | 59.0 |
| Git ignore | 42.5 | 42.0 | 26.0 | 26.0 |
| Inspect entries | 57.5 | 58.5 | 56.0 | 56.5 |
| Classify | 5.0 | 5.0 | 5.0 | 5.0 |
| Hash | 32.5 | 34.0 | 22.5 | 23.0 |
| All views | 137.0 | 15.0 | 0.0 | 0.0 |
| Check stamps | - | 3.0 | - | 0.0 |
| Pre-read | 133.0 | 0.0 | 0.0 | 0.0 |
| Follow recursive roots | 0.0 | 9.5 | 0.0 | 0.0 |
| Merge and compare | 3.0 | 3.0 | 0.0 | 0.0 |
| Known views (count) | 7087.0 | 7087.0 | 5.5 | 5.5 |
| Pre-read (count) | 7087.0 | 13.0 | 5.5 | 0.0 |
| Reached recursively (count) | 231.0 | 231.0 | 0.0 | 0.0 |
| Whole look | 455.0 | 336.0 | 299.5 | 286.5 |

Pre-read counts exclude recursive reads done on demand. A stamp hit alone is not a final reuse count. All three safety mutations went red in 52401983260: without the time check, without matching the stamp, without the loss check. No discovery, deferred-drain or save fence was removed.

### Five looks after Vitest in a fresh store

All six 13/67 breaks on H show the same sequence. Example: 13 break round 1, seconds from the edit. Vitest finished at 7.324 s and the owner was free at 7.384 s.

1. 7.449 to 7.711: a deferred full pass before rediscovery. This is not a `relist_ended` marker. On completion, learning new inputs can send verification back to discovery (`assembly/complete.rs:382-394`, `assembly/learn.rs:246-280,407-412`, `assembly/drive.rs:182-186,226-232`).
2. 7.782 to 8.045: an explicit fence after discovering the remaining readers (`assembly/drive.rs:488-497`).
3. 8.203 to 8.587: registering new inputs. `discover_more=3` shows both unobserved inputs and changed extras, not a change to the declared set. Keying returns no index and asks for a full pass (`keying/mod.rs:196-232`, `assembly/complete.rs:219-222`). One view has become ten.
4. 8.897 to 9.164: another deferred full pass, no hint paths, before the next key. This matches the required reconciliation after installing changed watch rules (`listing/mod.rs:436-449`, `squeal-watch/src/native.rs:115-130`). The trace identifies the drain, not an exclusive request source.
5. 9.435 onward: after inventory ack at 9.427, the final completion check before saving (`assembly/drive.rs:512-532`, `assembly/complete.rs:441-449`). This prevents the time spent waiting for the writer from becoming an unchecked window.

## 15-minute background series

Three paired rounds. Six edits 150 s apart, no extra status reader. As [before](../own-speed/README.md), count groups over four files launched during the window, followed to their final report. Interval zero is carry-in, excluded from completions. Active time includes carry-in clipped at both boundaries. Completions include repeats.

| Round | S finished / saved | L finished / saved | H finished / saved |
|---|---:|---:|---:|
| 1 | 676/616 | 637/606 | 639/610 |
| 2 | 632/560 | 572/529 | 574/531 |
| 3 | 681/609 | 623/578 | 574/531 |
| Total | 1989/1785 | 1832/1713 | 1787/1672 |

All 54 steady edits returned a result matching plain Vitest. No missing reports or key samples. The saved count for H was 97.6% of L and 93.7% of S. This does **not** establish no loss. The three paired differences H minus L were +4, +2 and −47. In round 3 the few fix group finished 123 vs 148 and the 13 break group 181 vs 200. H's latter group reported just after the next edit, L's just before. The next group started 35.300 vs 11.637 s after that edit. This does not isolate a cause for the round difference.

Median wait to the first background group was 22.120 / 30.523 / 31.033 s (S/L/H). Background groups were active for 2,176 / 2,170 / 2,143 of 2,700 s. All 119 L and 115 H finished but unsaved results had moved keys. S had 189 moved keys and 15 other unsaved finishes that the key samples cannot explain. Unfinished members of a group are separate from unsaved finishes.

## Separate check: hints from background writes

Not included in the directory timing above. A hint was spending a cut on an unchanged import or on a removal. `ddfc00df23` on `22fc265b72` reads at most 1 MiB plus a growth check, through no-follow parents and leaf. It requires a present blob in the ledger and a different regular-file hash. This can only schedule cancellation. Any doubt falls back to observation. A real intermediate change visible during a restore can still cause a cut. The confirmation test now waits for the real watcher debounce with the owner clock frozen.

[Red 52405103606](https://github.com/hearsay-tools/squeal/actions/runs/52405103606): touch, rewrite and restore each cut spuriously. [Paired shapes 52406756234](https://github.com/hearsay-tools/squeal/actions/runs/52406756234): the reviewer's 60-file case on the pre-hint base and the repair, one pair per shape. First result with an unrelated real edit every 10 seconds, seconds from start:

| Background write | Base | Repair | First edit reported on each |
|---|---:|---:|---:|
| Touch | 22.667 | 22.439 | 2 |
| Identical | 22.849 | 23.003 | 2 |
| Restore | 24.092 | 24.182 | 2 |

One cut on each side per editing case. No cut in the six no-edit pairs, including the three slow shapes. No wrong results. This run's separate confirmation synchronization test failed: deferring a batch inhibited comparison. [Final proof 52408475617](https://github.com/hearsay-tools/squeal/actions/runs/52408475617) used read-only debounce synchronization instead. Its patch matches `git diff -U0 22fc265b72 ddfc00df23`. On Ubuntu with Node 22.19.0 and 26.13.0, per order: 55 focused checks, 193 registration including the ignored owed Vitest failure test, engine remote 371, files 106, rest 468. Zero failures. Formatting and clippy passed. Not tested on macOS. No paired speed claim for the combined merge `262cbcae77`.
