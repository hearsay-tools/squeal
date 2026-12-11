# Idle daemon memory: 0.1.786 vs 0.1.789

Runs from `2026-12-11-0.1.786-1-vs-0.1.786-2-bogomips-8584-size-l`, `2026-12-11-0.1.786-1-vs-0.1.786-2-bogomips-8584-wt-3`, `2026-12-11-0.1.786-1-vs-0.1.786-2-bogomips-8584-squeal`, `2026-12-11-0.1.789-1-vs-0.1.789-2-bogomips-8584`.

Machine: AMD EPYC, BogoMIPS 8583.8 (family 26 model 68), 4 vCPU, 7.8 GiB, kernel 6.8.0-117-generic, ldd (Ubuntu GLIBC 2.39-0ubuntu8.8) 2.39. Node v26.13.0. SHA-256 2396/2417/2379/2500/2532/2535/2332/2324/2373/2474/2448/2461 MiB/s. Started 2026-12-11T06:13:23.924Z, ended 2026-12-11T10:03:00.713Z.

Reading 1: 120 s after the last daemon's idle GC following the work; reading 2: 300 s after reading 1. MiB; PSS from smaps_rollup, RssAnon from status, classes from smaps (mem.mjs).

## size-l

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.786 (runs 2, daemons 2) | 0.1.789 (runs 2, daemons 2) | Δ 0.1.789 |
|---|---:|---:|---:|
| Daemon PSS | 261.2 (260.7–261.8) | 220.4 (200.6–240.2) | -40.8 |
| Daemon RSS | 305.8 (305.3–306.2) | 264.9 (245.1–284.7) | -40.9 |
| Daemon RssAnon | 243.0 (242.4–243.6) | 202.2 (182.4–222.0) | -40.8 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 58.3 (57.9–58.7) | 57.8 (57.6–57.9) | -0.5 |
|   WebAssembly memory | 1.9 (1.9–1.9) | 1.9 (1.9–1.9) | +0.0 |
|   glibc main arena ([heap]) | 95.7 (90.9–100.5) | 84.3 (64.4–104.2) | -11.4 |
|   glibc thread arenas | 72.8 (68.2–77.4) | 49.9 (49.8–49.9) | -22.9 |
|   other native anon (mmapped malloc chunks, stacks) | 14.0 (14.0–14.0) | 8.1 (8.0–8.1) | -6.0 |
|   file-backed PSS (node binary, libraries) | 18.2 (18.2–18.2) | 18.2 (18.2–18.2) | -0.0 |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) | 0.0 (0.0–0.0) | +0.0 |
| Store processes, PSS | 102.3 (100.6–104.0) | 88.9 (88.1–89.7) | -13.5 |
| Total PSS (daemons, children, store processes) | 363.6 (362.5–364.7) | 309.3 (290.4–328.3) | -54.3 |
| Total PSS per worktree | 363.6 (362.5–364.7) | 309.3 (290.4–328.3) | -54.3 |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.786 (runs 2, daemons 2) | 0.1.789 (runs 2, daemons 2) | Δ 0.1.789 |
|---|---:|---:|---:|
| Daemon PSS | 265.7 (263.5–267.9) | 226.6 (206.5–246.6) | -39.1 |
| Daemon RSS | 310.2 (307.9–312.5) | 271.1 (251.0–291.1) | -39.2 |
| Daemon RssAnon | 247.5 (245.3–249.7) | 208.4 (188.3–228.4) | -39.1 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 62.7 (60.4–65.1) | 63.9 (63.8–64.0) | +1.2 |
|   WebAssembly memory | 1.9 (1.9–1.9) | 1.9 (1.9–1.9) | +0.0 |
|   glibc main arena ([heap]) | 95.7 (90.9–100.5) | 84.3 (64.4–104.2) | -11.4 |
|   glibc thread arenas | 72.8 (68.2–77.4) | 49.9 (49.8–49.9) | -22.9 |
|   other native anon (mmapped malloc chunks, stacks) | 14.0 (14.0–14.0) | 8.1 (8.0–8.1) | -6.0 |
|   file-backed PSS (node binary, libraries) | 18.2 (18.2–18.2) | 18.2 (18.2–18.2) | -0.0 |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) | 0.0 (0.0–0.0) | +0.0 |
| Store processes, PSS | 101.4 (99.6–103.3) | 87.3 (85.9–88.6) | -14.1 |
| Total PSS (daemons, children, store processes) | 367.1 (363.0–371.2) | 313.9 (295.2–332.5) | -53.2 |
| Total PSS per worktree | 367.1 (363.0–371.2) | 313.9 (295.2–332.5) | -53.2 |

## wt-3

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.786 (runs 2, daemons 6) | 0.1.789 (runs 2, daemons 6) | Δ 0.1.789 |
|---|---:|---:|---:|
| Daemon PSS | 172.5 (153.4–201.8) | 152.4 (143.1–201.3) | -20.0 |
| Daemon RSS | 226.0 (207.0–255.4) | 206.0 (196.7–255.0) | -20.0 |
| Daemon RssAnon | 163.5 (144.5–192.7) | 143.5 (134.1–192.3) | -20.0 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 44.4 (42.8–48.0) | 44.7 (42.7–46.0) | +0.3 |
|   WebAssembly memory | 1.8 (1.8–1.9) | 1.8 (1.8–1.9) | +0.0 |
|   glibc main arena ([heap]) | 48.4 (45.4–64.4) | 43.1 (40.4–55.8) | -5.3 |
|   glibc thread arenas | 42.5 (38.0–78.3) | 42.9 (30.9–79.9) | +0.4 |
|   other native anon (mmapped malloc chunks, stacks) | 16.0 (14.0–16.5) | 10.1 (8.1–17.5) | -5.9 |
|   file-backed PSS (node binary, libraries) | 9.0 (8.9–9.0) | 9.0 (9.0–9.0) | -0.0 |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) | 0.0 (0.0–0.0) | +0.0 |
| Store processes, PSS | 75.5 (75.1–76.0) | 69.3 (68.0–70.6) | -6.2 |
| Total PSS (daemons, children, store processes) | 598.1 (582.8–613.4) | 561.3 (553.5–569.2) | -36.8 |
| Total PSS per worktree | 199.4 (194.3–204.5) | 187.1 (184.5–189.7) | -12.3 |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.786 (runs 2, daemons 6) | 0.1.789 (runs 2, daemons 6) | Δ 0.1.789 |
|---|---:|---:|---:|
| Daemon PSS | 171.5 (154.7–201.4) | 151.9 (143.6–201.8) | -19.6 |
| Daemon RSS | 225.1 (208.4–255.1) | 205.6 (197.2–255.4) | -19.5 |
| Daemon RssAnon | 162.6 (145.8–192.4) | 143.0 (134.6–192.8) | -19.6 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 45.0 (43.8–47.8) | 43.9 (43.5–44.9) | -1.0 |
|   WebAssembly memory | 1.8 (1.8–1.9) | 1.8 (1.8–1.9) | +0.0 |
|   glibc main arena ([heap]) | 48.4 (45.4–64.4) | 43.1 (40.4–55.8) | -5.3 |
|   glibc thread arenas | 42.5 (38.0–78.3) | 42.9 (30.9–79.9) | +0.4 |
|   other native anon (mmapped malloc chunks, stacks) | 16.0 (14.0–16.5) | 10.1 (8.1–17.5) | -5.9 |
|   file-backed PSS (node binary, libraries) | 9.0 (8.9–9.0) | 9.0 (8.9–9.0) | -0.0 |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) | 0.0 (0.0–0.0) | +0.0 |
| Store processes, PSS | 75.2 (75.1–75.3) | 69.8 (68.5–71.1) | -5.5 |
| Total PSS (daemons, children, store processes) | 598.9 (585.0–612.7) | 560.7 (550.0–571.4) | -38.2 |
| Total PSS per worktree | 199.6 (195.0–204.2) | 186.9 (183.3–190.5) | -12.7 |

## squeal

### Reading 1 (idle GC + after-gc)

| MiB, median (range) | 0.1.786 (runs 2, daemons 2) | 0.1.789 (runs 2, daemons 2) | Δ 0.1.789 |
|---|---:|---:|---:|
| Daemon PSS | 363.2 (352.4–373.9) | 343.7 (342.3–345.2) | -19.4 |
| Daemon RSS | 407.8 (396.9–418.6) | 388.3 (386.8–389.8) | -19.5 |
| Daemon RssAnon | 344.5 (333.8–355.3) | 325.0 (323.6–326.4) | -19.5 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 160.4 (151.7–169.1) | 143.2 (143.1–143.3) | -17.2 |
|   WebAssembly memory | 3.6 (3.6–3.6) | 3.6 (3.6–3.6) | +0.0 |
|   glibc main arena ([heap]) | 122.3 (120.2–124.4) | 125.9 (124.5–127.2) | +3.6 |
|   glibc thread arenas | 43.9 (43.8–44.0) | 40.6 (37.4–43.9) | -3.3 |
|   other native anon (mmapped malloc chunks, stacks) | 14.0 (14.0–14.0) | 11.4 (8.1–14.7) | -2.6 |
|   file-backed PSS (node binary, libraries) | 18.6 (18.6–18.7) | 18.7 (18.7–18.8) | +0.1 |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) | 0.0 (0.0–0.0) | +0.0 |
| Store processes, PSS | 112.5 (112.4–112.6) | 88.6 (88.5–88.7) | -23.9 |
| Total PSS (daemons, children, store processes) | 475.7 (465.0–486.3) | 432.3 (430.9–433.7) | -43.4 |
| Total PSS per worktree | 475.7 (465.0–486.3) | 432.3 (430.9–433.7) | -43.4 |

### Reading 2 (5 min later)

| MiB, median (range) | 0.1.786 (runs 2, daemons 2) | 0.1.789 (runs 2, daemons 2) | Δ 0.1.789 |
|---|---:|---:|---:|
| Daemon PSS | 358.7 (351.4–366.1) | 349.5 (347.8–351.2) | -9.2 |
| Daemon RSS | 403.4 (395.9–410.8) | 394.1 (392.4–395.9) | -9.3 |
| Daemon RssAnon | 340.1 (332.8–347.4) | 330.8 (329.2–332.5) | -9.3 |
|   V8 heaps (anon below 0x4000_0000_0000, code range) | 155.9 (150.5–161.2) | 149.0 (148.7–149.4) | -6.8 |
|   WebAssembly memory | 3.6 (3.6–3.6) | 3.6 (3.6–3.6) | +0.0 |
|   glibc main arena ([heap]) | 122.3 (120.2–124.4) | 125.9 (124.5–127.2) | +3.6 |
|   glibc thread arenas | 44.0 (43.8–44.2) | 40.6 (37.4–43.9) | -3.4 |
|   other native anon (mmapped malloc chunks, stacks) | 14.0 (14.0–14.0) | 11.4 (8.1–14.7) | -2.6 |
|   file-backed PSS (node binary, libraries) | 18.7 (18.6–18.7) | 18.7 (18.7–18.8) | +0.1 |
| Daemon's child processes but store processes, PSS | 0.0 (0.0–0.0) | 0.0 (0.0–0.0) | +0.0 |
| Store processes, PSS | 111.4 (111.1–111.6) | 87.3 (87.2–87.3) | -24.1 |
| Total PSS (daemons, children, store processes) | 470.1 (463.0–477.2) | 436.8 (435.1–438.5) | -33.3 |
| Total PSS per worktree | 470.1 (463.0–477.2) | 436.8 (435.1–438.5) | -33.3 |

