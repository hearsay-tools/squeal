# Child tree probe

From `rust/`, on both the base and candidate source:

```sh
CARGO_BUILD_JOBS=2 cargo build --locked --release -p squeal-ps --example children
cp target/release/examples/children /tmp/children-before # use children-after for the candidate
```

Run the two executables alternately on the same isolated machine. Pick an allowed
CPU from `/proc/self/status` and use `taskset -c <cpu>`. Create an empty directory
for the last argument. For example:

```sh
mkdir -p /tmp/children-empty
/tmp/children-before command siblings 10000 1 1 /tmp/children-empty
/tmp/children-after command siblings 10000 1 1 /tmp/children-empty
```

The arguments are `below|command siblings|typical|chain N repeats iterations root`.
The timer excludes fixture creation, includes output consumption, and reports
nanoseconds per call. Check output length and checksum equality across versions.
`below` walks from PID 1; `command` runs the real public `ps_command --full`
with an injected source of ordinary unmarked processes. Its clock and wait are
injected, so the real two-second sampling delay and OS reads are excluded.
These are release microbenchmarks, not real system command latencies.

`siblings` makes all N rows children of unrelated PID 1, reproducing the scout's
extreme host distribution without creating OS processes. `typical` gives each
parent at most ten children. `chain` gives each parent one child and serves as a
negative control. Use N=0, 10, 100, 1000, 10000, 50000, seven alternating pairs,
and enough iterations to resolve short calls (100 for N<=100, 10 for N=1000,
1 above that). Large chains through the command can stress other ancestry walks;
use them for `below`, and limit command chains to N<=1000.

The committed probe contains no allocator instrumentation or unsafe code.
Cumulative allocated bytes count every allocation/reallocation request during
a call, including freed and replaced buffers. They are not peak memory. A
process's maximum RSS from `/usr/bin/time -v` also includes its fixture and
runtime. Neither metric is interchangeable with peak incremental live heap.

`python3 crates/squeal-ps/examples/children-pair.py /tmp/children-before
/tmp/children-after /tmp/children-empty > pairs.csv` runs that grid, alternates
AB/BA order, pins to the first allowed CPU, and rejects changed output. Put the
three arguments on the same command line. The script's `before` is baseline
`81a980abab`; copy this example and script onto that source to build its probe.
Set `CHILDREN_WARM=1` for the same grid with the first timed batch in each
process discarded. Keep cold and warm CSVs separate; allocator reuse can make a
large difference for the baseline's repeated copying.
