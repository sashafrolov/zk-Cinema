# Reproducing with Docker

This packages VIMz's benchmark suite (`benchmark.sh`: prove + verify image
transformations with the `vimz` Nova prover, reproducing Tables 4 & 5 of the
[PETS 2025 paper](https://eprint.iacr.org/2024/1063)) so you don't need
Rust, Node 16, circom, etc. installed on your host.

**Scope:** the image bundles `samples/JSON/` (the HD/4K sample inputs) and
`benchmark.sh`. It does *not* bundle `py_modules` (the Python GUI for
preparing your own images) or `contracts` (the Solidity marketplace) --
those aren't part of the benchmark flow. See `README.md` for those.

## 1. Circuit compilation is baked in at build time

Unlike proving/verifying itself, `circom -> r1cs + C++ witness generator`
compilation is deterministic and can take minutes to hours per circuit (see
`README.md`), so it's done once at `docker build` time via the
`BUILD_CIRCUITS` build-arg, not repeated on every `docker run`.

The default only builds the pair the upstream repo's own `vimz.sh --quick`
mode uses -- enough for a fast smoke test:

```bash
docker build -t vimz-proof .
```

To reproduce Table 4 (all 7 HD transformations), widen it:

```bash
docker build -t vimz-proof \
  --build-arg BUILD_CIRCUITS="grayscale_step_HD.circom optimized_crop_step_HD.circom contrast_step_HD.circom brightness_step_HD.circom sharpness_step_HD.circom resize_step_HD.circom blur_step_HD.circom" \
  .
```

Expect **3-7 hours** for that build (per `vimz.sh`'s own estimate) and
several GB of image size. Add `_4K` variants (e.g.
`grayscale_step_4K.circom`) to the list if you also want 4K circuits --
these are larger and slower still.

Any transformation/resolution pair you didn't bake in fails fast at
`docker run` time with a clear error telling you which `.circom` file to
add, rather than silently trying (and failing) to compile inside the
container.

## 2. Run

```bash
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD/results:/results" vimz-proof HD grayscale crop
```

Or with Compose (same default baked into `docker-compose.yml`):

```bash
docker compose build
UID=$(id -u) GID=$(id -g) docker compose run --rm vimz
```

Output (proof JSON, and for multi-transformation runs the per-command
`.output`-style logs -- see `README.md`'s "Sample output" section) lands in
whatever directory is your container's `/results`. Mount a host directory
there (`-v "$PWD/results:/results"`, already wired up in
`docker-compose.yml`) to keep it after the container exits.

**`--user "$(id -u):$(id -g)"` / `UID=... GID=...`:** without it, the
container runs as root, so everything it writes into the bind-mounted
`./results` comes out root-owned on the host -- annoying to clean up later
(needs `sudo rm -rf results`). Compose won't pick up `UID`/`GID` unless
you export them on the invocation as shown; they aren't exported by your
shell by default.

### Command-line arguments

```
docker run --rm --user "$(id -u):$(id -g)" -v "$PWD/results:/results" vimz-proof [--reference-cores N] [--reference-label L] <resolution> [transformation ...]
```

| Argument | Values | Default |
|---|---|---|
| `--reference-cores` | core count | `96` |
| `--reference-label` | free text | `C4D (96 cores)` |
| `resolution` | `HD` or `4K` | `HD` |
| `transformation` (repeatable) | `grayscale` `brightness` `sharpness` `resize` `blur` `contrast` `crop` | `grayscale crop` |

`--reference-cores`/`--reference-label` (if given, must come before
`resolution`) name the machine our own reproduction runs were measured on
-- a C4D instance, 96 cores -- so a reviewer rerunning this immediately
sees whether their hardware matches. Pass `--reference-cores 0` to turn
the check off.

- **One transformation:** runs in the foreground, output streams live.
- **Multiple transformations:** run in parallel (reproduces Table 5), each
  logged to its own file under `/results` -- see `README.md`'s
  "Reproducing Parallel Experiments" tip for which combinations map to
  which paper table entries (e.g. `HD contrast sharpness grayscale` for
  the `Cn-Sh-Re` row).
- **4K:** the sample JSON ships compressed (`*.tar.xz`) to keep the image
  build context small; `benchmark.sh` decompresses on first use
  automatically.

You can also get a shell for debugging: `docker run --rm -it vimz-proof bash`.

