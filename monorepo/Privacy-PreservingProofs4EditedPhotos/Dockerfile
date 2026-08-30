# syntax=docker/dockerfile:1
#
# Reproduces the proof-generation pipeline for
# "Trust Nobody: Privacy-Preserving Proofs for Edited Photos with Your Laptop".
#
# Default build (fast, no native prover):
#   docker build -t edited-photo-proofs .
#
# Build with the native rapidsnark prover too (slower build, faster proving —
# needed to reproduce the paper's timing numbers, not just correctness):
#   docker build --target runtime-rapidsnark -t edited-photo-proofs:rapidsnark .
#
# ---------------------------------------------------------------------------
# Stage: build circom itself (pinned to the version this repo was tested
# against) so the runtime image doesn't need a Rust toolchain.
# circom's Cargo.lock uses lockfile format v4 (needs Cargo >=1.78), so we
# use a floating "latest stable" tag rather than pinning an old Rust image.
# ---------------------------------------------------------------------------
FROM rust:slim-bookworm AS circom-builder
RUN apt-get update && apt-get install -y --no-install-recommends git ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN git clone --depth 1 --branch v2.2.3 https://github.com/iden3/circom.git /circom
WORKDIR /circom
RUN cargo build --release

# ---------------------------------------------------------------------------
# Stage: fetch circomlib (only dependency the circuits actually include,
# via the relative "../node_modules/circomlib/..." path used throughout
# circuits/base/*.circom).
# ---------------------------------------------------------------------------
FROM node:16-bookworm-slim AS circomlib-fetch
WORKDIR /circuits
RUN npm install circomlib@2.0.5

# ---------------------------------------------------------------------------
# Stage: optional native prover (rapidsnark). Only built when explicitly
# requested via --target runtime-rapidsnark; skipped otherwise.
# ---------------------------------------------------------------------------
FROM debian:bookworm-slim AS rapidsnark-builder
RUN apt-get update && apt-get install -y --no-install-recommends \
        git build-essential cmake libgmp-dev libsodium-dev nasm m4 pkg-config curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN git clone https://github.com/iden3/rapidsnark.git /rapidsnark
WORKDIR /rapidsnark
RUN git submodule update --init --recursive
RUN ./build_gmp.sh host
RUN make host

# ---------------------------------------------------------------------------
# Stage: runtime — everything needed to run generate_proof.py end to end.
# Node is required at runtime (snarkjs is a Node CLI), and the circuit
# compile step needs a C/C++ toolchain because circom's default witness
# generator is compiled per-circuit as native code.
# ---------------------------------------------------------------------------
FROM node:16-bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
        python3 python3-venv python3-pip \
        build-essential nasm libgmp-dev \
        libglib2.0-0 libgomp1 libsm6 libxext6 \
        curl ca-certificates xxd time \
    && rm -rf /var/lib/apt/lists/*

RUN npm install -g snarkjs@0.7.6

RUN python3 -m venv /opt/venv
ENV PATH="/opt/venv/bin:${PATH}"
# Without a TTY (plain `docker run`, no -it), Python fully block-buffers
# stdout instead of line-buffering it — progress prints would sit invisible
# until the buffer fills or the process exits, looking like a hang.
ENV PYTHONUNBUFFERED=1

WORKDIR /app

COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

COPY --from=circom-builder /circom/target/release/circom /usr/local/bin/circom
COPY --from=circomlib-fetch /circuits/node_modules ./circuits/node_modules

COPY circuits/base ./circuits/base
COPY scripts ./scripts
COPY test ./test
COPY generate_proof.py .
COPY entrypoint.sh .

RUN chmod +x entrypoint.sh scripts/*.sh scripts/proving_system/*.sh \
    && mkdir -p circuits/tiles input output /data/ptau

# circomlib lives locally under circuits/node_modules (see circomlib-fetch
# stage) — this is a defensive fallback for any future absolute imports.
ENV CIRCOMLIB_PATH=/app/circuits/node_modules
# Left unset: prover.sh already falls back to snarkjs when this path
# doesn't exist. The runtime-rapidsnark stage below sets it.
ENV RAPIDSNARK=""

ENTRYPOINT ["./entrypoint.sh"]

# ---------------------------------------------------------------------------
# Stage: runtime + rapidsnark. Opt-in via `docker build --target runtime-rapidsnark`.
# ---------------------------------------------------------------------------
FROM runtime AS runtime-rapidsnark
COPY --from=rapidsnark-builder /rapidsnark/package /opt/rapidsnark
ENV RAPIDSNARK=/opt/rapidsnark/bin/prover

# ---------------------------------------------------------------------------
# `docker build .` with no --target resolves to the LAST stage in the file,
# so this trivial alias keeps the plain (no-rapidsnark) image the default.
# ---------------------------------------------------------------------------
FROM runtime AS final
