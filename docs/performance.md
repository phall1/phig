# Performance

Phig keeps Git work off the terminal thread. Measurements below come from the
repository's benchmark harness, a 1,000-commit fixture, and the same host for
both binaries. They are one local comparison, not portable latency claims.

## Method

`scripts/benchmark.py` uses only the Python standard library. It creates or
validates the fixture with `scripts/make-benchmark-repo.sh` (1,000 commits
across 100 paths, fixture version 2), then measures each named binary in one
pass:

1. **Warm snapshot.** Three warmup calls to
   `<binary> --repo <fixture> snapshot log`, then 20 timed subprocess runs. The
   reported number is wall time for the whole process, including startup, Git,
   and writing one JSON snapshot.
2. **First useful frame.** Ten launches of
   `<binary> --repo <fixture> --no-config --no-alt-screen` in a real
   pseudo-terminal sized to 100 by 28, with `TERM=xterm-256color` and
   `NO_COLOR=1`. Timing starts before the child spawn and stops when the
   terminal stream first contains the fixture's short `HEAD` ID (the first
   rendered history row). The harness then sends `q`, reaps the process, and
   checks exit 0. The reported number is process start to first useful frame.
3. **Peak RSS.** `wait4` resource usage for each launched process, normalized
   from Linux KiB or Darwin bytes to MiB; the table reports the largest of the
   ten samples.
4. **Binary size.** File size in bytes, shown in MiB.
5. **Gates.** The harness passes when warm snapshot p95 is at most 500 ms,
   first-frame p95 is at most 1000 ms, and binary size is at most 15 MiB.

`--json` prints the full record: source commit and dirty state, fixture commit
and counts, platform, machine, Python, Git version, per-binary percentiles, and
the gate result. Percentiles are nearest-rank with ceiling rounding.

### Commands

Build the candidate with the pinned compiler, then run the benchmark:

```sh
B=$(scripts/toolchain.sh)
"$B" build phig.main -o target/release/phig
python3 scripts/benchmark.py \
  --repository /tmp/phig-benchmark \
  --commits 1000 \
  --binary blood=target/release/phig \
  --binary baseline=/path/to/phig-1.10.0/phig \
  --json
```

The benchmark regenerates the fixture at `--repository` when it is absent or
does not match its recorded metadata; `--commits` controls its size. To measure
another binary, repeat `--binary NAME=PATH`; the first binary is the comparison
baseline in the JSON's `comparisons` array. `scripts/benchmark.sh` is a small
wrapper around the same script, and `just bench` builds `target/release/phig`
first and runs it.

## Measured comparison

Measured on 2026-12-23 on one shared Linux x86-64 host
(`Linux-7.0.0-1022-gcp-x86_64-with-glibc2.43`), Git 2.53.0, Python 3.14.4.
phig 2.0.0 was built from commit `c201ee7cba7251016df36ad71bfa432060c150b8` with
the pinned Blood compiler and `BLOOD_CPU=generic`, as release archives are.
phig 1.10.0 is the Rust release build. Each binary had 40 warm snapshot samples
(`--snapshot-samples 40`) and 30 terminal samples (`--pty-samples 30`).

| Metric | phig 2.0.0 | phig 1.10.0 |
| --- | ---: | ---: |
| Warm snapshot p50 | 15.5 ms | 16.6 ms |
| Warm snapshot p95 | 16.7 ms | 30.9 ms |
| First useful frame p50 | 16.0 ms | 21.5 ms |
| First useful frame p95 | 18.7 ms | 29.4 ms |
| Release binary size | 3.03 MiB | 3.48 MiB |
| Peak RSS, largest terminal sample | 25.0 MiB | 23.0 MiB |

Both binaries met the harness gates. phig 2 uses about 2 MiB more memory at
peak. The harness measures the binaries one after the other and other work was
running on the host, so small differences are within its variation.

## What these numbers cover

- Warm snapshot measures a complete CLI process writing `phig snapshot log` for
  the fixture.
- First useful frame measures process startup, terminal setup, initial Git
  history load, and delivery of the first rendered history row to the PTY.
- Peak RSS is the maximum reported by `wait4` across the sampled PTY processes.
- They do not measure interactive navigation latency, diff painting on large
  patches, very large histories, idle CPU, memory under a 100,000-commit stress
  fixture, or behavior on other hardware and operating systems. No such targets
  are claimed here.
