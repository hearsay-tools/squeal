# Issue 382 throwaway probe

Run only in a disposable boat.dev sandbox. `probe.sh` creates its own Git fixture at `~/probe-run` and expects the unmodified Squeal 0.1.812 runtime at `~/runtime`. It does not run this repository's suite. The temporary source module lasts one second, and a second file keeps the checkpoint open for five seconds.
