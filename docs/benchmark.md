# Local host benchmarks

CachyOS x86_64, rustc 1.100.1. Same workstation and fixtures; default 0.8.0 release versus 0.9.0 thin LTO, one codegen unit, optimization level 3, stripped symbols. Retained unwind/error behavior; host debug builds and independently linked target firmware ELFs are unaffected. Binary: **1,625,016 → 1,210,368 bytes** (25.5% smaller). No new dependencies.

| Workload | Before ms | After ms | Before peak KiB | After peak KiB |
|---|---:|---:|---:|---:|
| startup | 0.677 | 0.541 | 3256 | 3080 |
| menu | 0.802 | 0.666 | 3300 | 3120 |
| log | 1.619 | 1.474 | 3408 | 3272 |
| signal | 10.824 | 11.583 | 5468 | 5180 |
| elf | 19.906 | 23.956 | 10400 | 10136 |
| firmware | 3.711 | 4.378 | 4476 | 4424 |
| virtual | 0.659 | 0.718 | 3460 | 3280 |

`python3 tools/bench-host.py /absolute/path/to/binary` uses a warm-up and seven timed child processes per case (median wall time). Memory is the median of three separate peak RSS observations via a native fork/exec/wait4 helper; descendants are not individually profiled. Menu uses a private 90-column PTY with exit queued, so it includes render and exit, not human response time. Startup runs `--version`. Saved log repeats the supplied transcript 200 times; signal uses 65,536 generated rows; ELF and application image are the preserved local N8 artifacts. Virtual runs `healthy`. Filesystem cache is warm; CPU frequency and scheduling are uncontrolled.

RSS decreased across these samples. Startup, menu and saved log were faster in this run; signal, ELF, image inspection and the virtual scenario were slower. In particular these timings include system digest helpers; they are not isolated parser benchmarks. The profile was retained for the measured size/RSS reductions, **not** a claim of universal speedup. Individual profile flags were not benchmarked in isolation.

Review: serial framing already caps pending bytes and checks deadlines. File and finding bounds, no-overwrite reports, and offline decoder precision checks remain. Signal rows no longer allocate a field vector per sample; bounded artifact reads reserve known length and case-insensitive catalog searches avoid allocating lowercase copies. Full input buffers remain intentional where needed for checksum/format validation. No device throughput was measured.
