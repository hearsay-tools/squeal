# alloc-probe (throwaway)

Spec 032 research, `toolchain-and-platform` Q3. Not part of any build; delete freely.
Build output goes to `$TMPDIR`, never here. `run.sh` builds the three variants with
`-j 2` under `nice` and prints idle RSS samples. Linux only (reads `/proc/self/statm`).
`Cargo.lock` is not kept.
