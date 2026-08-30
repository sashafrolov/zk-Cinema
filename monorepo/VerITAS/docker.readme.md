# Reproducing with Docker

This packages VerITAS's hash-proof benchmark (`examples/veritas.rs`: a
FRI-based/plonky2 SNARK proving + verifying knowledge of a
Poseidon-committed image hash) so you don't need Rust nightly, the exact
dependency versions, etc. installed on your host.

**Scope:** only `examples/veritas.rs` is wired up here — the primary flow
this repo's `README.md` walks through. The other examples (`opt-veritas`,
`blur`, `resize`, `crop`, `gray`, `generate-a-coms`) each hardcode a
*different* set of constants (`H_ORIG`/`W_ORIG`, `OLD_SIZE`/`NEW_SIZE`, etc.
— not `PIXELS`/`EXPONENT`), so they're not covered by this image's
`--pixels`/`--exponent` flags. See `README.md` for how to run those by hand.

## 1. Build

```bash
docker build -t veritas-proof .
```

Takes a few minutes — builds the full plonky2/rayon dependency tree once
so later runs only do a fast incremental rebuild.

## 2. Run

```bash
docker run --rm veritas-proof --pixels 2764800 --exponent 8
```

Or with Compose (same defaults baked into `docker-compose.yml`):

```bash
docker compose build
docker compose run --rm veritas
```

No volumes needed — unlike the ptau file in the other repo, there's nothing
expensive to download or cache here. Test images are synthetic random data
(`genpic.py`, stdlib-only, no seed) regenerated fresh on every run.

### CLI flags
| Flag | Default | Meaning |
|---|---|---|
| `--pixels` | `2764800` | Number of pixels (`D` in the paper) — `2764800` = 1280×720×3 (RGB). |
| `--exponent` | `8` | Bit depth — pixel values in `[0, 2^EXPONENT)`. |
| `--reference-cores` | `96` | Core count to compare this run's hardware against (a C4D machine). Pass `0` to disable the check. |
| `--reference-label` | `C4D (96 cores)` | Name shown in the hardware mismatch warning. |

**Why compile-time constants:** `PIXELS`/`EXPONENT` (and a derived `DEGREE`,
the FRI domain size) are Rust `static`/`const` values in
`examples/veritas.rs`, not runtime arguments — this is how the upstream
`README.md` documents changing them too ("in `veritas.rs`, edit line 45...").
The entrypoint automates that edit with `sed`, computes `DEGREE` as the next
power of two ≥ `PIXELS + 2^EXPONENT` (get this wrong and it silently
underflows a `usize` in release mode — this is why it's computed for you,
not something you should hand-edit), and rebuilds before running.

## 3. What you get

Output streams live. Hardware info first:

```
------------------------------------------------------------
HARDWARE (this run)
  CPU:   <model>
  Cores: <N> logical
  RAM:   <N> GB
  ⚠ WARNING: this run used <N> cores vs C4D (96 cores)'s 96.
    Timing numbers below are NOT directly comparable to that run.
------------------------------------------------------------

GENERATING PROOF: PIXELS=2764800 EXPONENT=8 (derived DEGREE=4194304)
==> Generating 2764800-pixel test images (max value 2^8)...
==> Building (incremental — only examples/veritas.rs changed) and running...
```

...then the program's own step-by-step timing (unmodified, exactly as
`examples/veritas.rs` prints it — this is the "intermediate output"):

```
"w interpolation done"; time since start 0.0142; time since last check: 0.0142
"z and v interpolation done"; time since start 0.0301; time since last check: 0.0159
...
"proving done"; time since start 4.82; time since last check: 0.11
...
"verification done"; time since start 4.94; time since last check: 0.12
```

(units are minutes; "time since start" at `"proving done"` /
`"verification done"` are effectively the Prover / Verifier wall-clock
splits.) Finally, `/usr/bin/time -v`'s own summary prints (peak memory is
the `Maximum resident set size` line).

## Notes / gotchas

- **Non-deterministic data.** `genpic.py` uses unseeded `random`, so every
  run proves/verifies a fresh random image — fine for benchmarking timing
  and memory, not meant for bit-for-bit reproducible output.
- **Discrete jumps in cost.** Because `DEGREE` snaps to the next power of
  two, e.g. `--pixels 2764801` costs the same as `--pixels 4194047` — both
  need `DEGREE=4194304`. Don't read too much into small `--pixels` deltas.
- **This rebuilds on every `docker run`.** Cheap (incremental, one changed
  file) but not free. If you're sweeping many sizes, expect each run to pay
  a small rebuild + relink cost on top of the actual proving/verifying time.
