# syntax=docker/dockerfile:1
#
# Reproduces VerITAS's hash-proof benchmark (examples/veritas.rs): a
# FRI-based (plonky2) SNARK proving + verifying knowledge of a
# Poseidon-committed image hash.
#
# PIXELS/EXPONENT are compile-time Rust constants, not CLI flags to a
# binary — the entrypoint patches examples/veritas.rs and rebuilds
# (incrementally, since dependencies are pre-compiled into this image)
# for whatever size you request at `docker run` time.
#
#   docker build -t veritas-proof .
#   docker run --rm veritas-proof --pixels 2764800 --exponent 8

FROM rust:slim-bookworm AS runtime

# Pinned to the exact nightly this was validated against (rust-toolchain.toml
# only says "nightly", which floats over time and could break silently).
ARG RUST_NIGHTLY=nightly-2026-05-22

RUN apt-get update && apt-get install -y --no-install-recommends \
        build-essential pkg-config python3 time ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
RUN sed -i "s/channel = \".*\"/channel = \"${RUST_NIGHTLY}\"/" rust-toolchain.toml \
    && rustup toolchain install ${RUST_NIGHTLY}

COPY src ./src
COPY examples ./examples
COPY genpic.py ./

# Pre-warm the dependency + example build cache. The entrypoint later
# sed-patches 3 constants in examples/veritas.rs and rebuilds — since only
# that one file changes, cargo's incremental cache (baked into this image
# layer) makes that a fast relink, not a from-scratch plonky2 build.
RUN cargo build --release --example veritas

COPY entrypoint.sh ./
RUN chmod +x entrypoint.sh

ENV PIXELS=2764800
ENV EXPONENT=8

ENTRYPOINT ["./entrypoint.sh"]
