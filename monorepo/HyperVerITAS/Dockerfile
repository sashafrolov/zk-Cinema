# syntax=docker/dockerfile:1
#
# Reproduces hyperveritas_impl's "Full System" benchmarks (Tables 3 & 7 of
# the paper): crop/grayscale proofs over a Boolean-hypercube polynomial IOP,
# with Brakedown and PST polynomial commitments.
#
# Scope: only the core hyperveritas_impl system (+ its hyperplonk /
# plonkish_basefold submodules). The `comparisons/` baselines (VerITAS,
# TilesProof, vimz, rapidsnark) are separate systems, already covered by
# their own Dockerfiles in the sibling VerITAS/ and
# Privacy-PreservingProofs4EditedPhotos/ repos — not duplicated here.
#
# Unlike those two, hyperveritas_impl's examples take the benchmark size as
# a runtime CLI argument (not a compile-time constant), so no source
# patching/rebuilding happens per run — only image-data generation.
#
#   docker build -t hyperveritas-bench .
#   docker run --rm -v hv_images:/data/images hyperveritas-bench --sizes "19 20 21"

FROM rust:slim-bookworm AS runtime

# Pinned to the exact nightly this was validated against. hyperveritas_impl
# has no rust-toolchain.toml of its own (unlike VerITAS) — without pinning,
# a fresh image would fall back to the base image's default *stable*
# toolchain and fail to compile (plonkish_backend uses nightly-only
# `#![feature(...)]` attributes — confirmed by hitting E0554 directly).
ARG RUST_NIGHTLY=nightly-2026-05-22

RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential pkg-config python3 python3-venv python3-pip time ca-certificates \
    && rm -rf /var/lib/apt/lists/*

RUN rustup toolchain install ${RUST_NIGHTLY} && rustup default ${RUST_NIGHTLY}

WORKDIR /app

# hyperplonk/ and plonkish_basefold/ are git submodules — copied here as
# plain files, already resolved via `git submodule update --init
# --recursive` on the host before `docker build` (COPY doesn't understand
# gitlinks, so this must already be a real checkout, not just a .gitmodules
# reference).
COPY hyperplonk ./hyperplonk
COPY plonkish_basefold ./plonkish_basefold

COPY hyperveritas_impl/Cargo.toml hyperveritas_impl/Cargo.lock ./hyperveritas_impl/
COPY hyperveritas_impl/src ./hyperveritas_impl/src
COPY hyperveritas_impl/examples ./hyperveritas_impl/examples

# Python venv for synthetic test-image generation (numpy + Pillow only).
# Staged under images_src/, NOT images/ — the entrypoint symlinks images/ to
# a cache volume at runtime, and that must not shadow these scripts.
RUN python3 -m venv /opt/venv
ENV PATH="/opt/venv/bin:${PATH}"
COPY hyperveritas_impl/images/requirements.txt ./hyperveritas_impl/images_src/
RUN pip install --no-cache-dir -r hyperveritas_impl/images_src/requirements.txt
COPY hyperveritas_impl/images/helper.py hyperveritas_impl/images/gen_720x1280.py ./hyperveritas_impl/images_src/

# helper.py's generateImages(19, 25) call is unconditional at module scope
# (no `if __name__ == "__main__":` guard) — every invocation generates all
# 7 sizes (~6.6GB) regardless of what's actually needed. Patch it to accept
# specific sizes as CLI args so the entrypoint only generates what's asked
# for.
RUN python3 - <<'PYEOF'
path = "hyperveritas_impl/images_src/helper.py"
with open(path) as f:
    content = f.read()
target = "generateImages(19, 25)\n"
assert target in content, "helper.py's expected generation call not found — upstream file may have changed"
content = content.replace(
    target,
    'if __name__ == "__main__":\n'
    '    import sys\n'
    '    for s in ([int(x) for x in sys.argv[1:]] or list(range(19, 26))):\n'
    '        generateImage(s)\n'
)
with open(path, "w") as f:
    f.write(content)
PYEOF

WORKDIR /app/hyperveritas_impl

# Pre-warm the shared dependency build + the 4 headline example binaries
# (Tables 3 & 7), so `docker run` doesn't pay a multi-minute first-compile
# cost on every fresh container.
RUN cargo build --release \
        --example hv_crop_brakedown --example hv_crop_pst \
        --example hv_gray_brakedown --example hv_gray_pst

WORKDIR /app
COPY entrypoint.sh ./
RUN chmod +x entrypoint.sh

ENTRYPOINT ["./entrypoint.sh"]
