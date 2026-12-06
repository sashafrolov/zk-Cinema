# syntax=docker/dockerfile:1
#
# Reproduces VIMz's benchmark suite (PETS 2025 paper, Tables 4 & 5):
# proving + verifying image transformations (crop/resize/contrast/
# grayscale/brightness/sharpness/blur) with the `vimz` Nova prover, against
# the HD/4K sample images in samples/JSON/.
#
# Circuit compilation (circom -> r1cs + C++ witness generator) is the
# expensive, mostly-static part of the pipeline (minutes-to-hours per
# circuit, see README.md), so it's baked into the image at `docker build`
# time via BUILD_CIRCUITS, not repeated on every `docker run`. The default
# below only bakes the 2 circuits needed for a quick smoke test (grayscale
# + optimized-crop @ HD, ~5-10 min build) -- this mirrors the upstream
# repo's own `vimz.sh --quick` convention. Widen BUILD_CIRCUITS to
# reproduce more of Table 4 (all 7 @ HD, ~3-7 hrs) or Table 5 (add the
# transformations needed for a given parallel-execution row). See
# docker.readme.md.
#
#   docker build -t vimz-proof .
#   docker run --rm -v "$PWD/results:/results" vimz-proof HD grayscale crop

FROM ubuntu:22.04 AS runtime

ENV DEBIAN_FRONTEND=noninteractive

# Matches README.md's "I-Dependencies": build-essential/nlohmann-json3-dev/
# libgmp3-dev/nasm are needed to compile circom's generated C++ witness
# generator; time/bc are used by build_circuits.sh and benchmark.sh.
RUN apt-get update && apt-get install -y --no-install-recommends \
        curl ca-certificates git \
        gcc build-essential nlohmann-json3-dev libgmp3-dev nasm \
        time bc xz-utils \
    && rm -rf /var/lib/apt/lists/*

# ---- Rust (stable) ----
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- --default-toolchain none -y \
    && rustup default stable

# ---- Node.js v16 + snarkjs ----
# README.md installs Node 16 via nvm; NodeSource is used here instead for a
# non-interactive Docker install of the same major version.
RUN curl -fsSL https://deb.nodesource.com/setup_16.x | bash - \
    && apt-get install -y --no-install-recommends nodejs \
    && rm -rf /var/lib/apt/lists/* \
    && npm install -g snarkjs

# ---- circom ----
# Pinned to the version README.md records as tested ("Circom @ 2.2.1").
ARG CIRCOM_REF=v2.2.1
RUN git clone --branch ${CIRCOM_REF} --depth 1 https://github.com/iden3/circom.git /tmp/circom \
    && cd /tmp/circom && cargo build --release && cargo install --path circom \
    && rm -rf /tmp/circom

WORKDIR /app

# ---- vimz (Nova prover) ----
COPY nova/Cargo.toml nova/Cargo.lock ./nova/
COPY nova/src ./nova/src
RUN cd nova && cargo build --release && cargo install --path .

# ---- circuits ----
COPY circuits/package.json ./circuits/
RUN cd circuits && npm install

COPY circuits/*.circom ./circuits/
COPY circuits/utils ./circuits/utils
COPY circuits/build_circuits.sh ./circuits/
RUN chmod +x circuits/build_circuits.sh

# The expensive step: circom -> r1cs + C++ witness generator for whichever
# circuits BUILD_CIRCUITS names.
#
# build_circuits.sh has no `set -e` and a `cd cpp_dir || exit` that only
# exits its own subshell -- so a broken circom/make invocation exits 0
# without producing anything. Verify each circuit's output explicitly so a
# broken build fails `docker build` loudly instead of silently shipping an
# image that fails every `docker run`.
ARG BUILD_CIRCUITS="grayscale_step_HD.circom optimized_crop_step_HD.circom"
RUN cd circuits && for c in ${BUILD_CIRCUITS}; do \
        echo "==> Building circuit: $c"; \
        ./build_circuits.sh "$c"; \
        prefix="${c%.circom}"; \
        if [ ! -f "${prefix}.r1cs" ] || [ ! -x "${prefix}_cpp/${prefix}" ]; then \
            echo "ERROR: build_circuits.sh did not produce ${prefix}.r1cs / ${prefix}_cpp/${prefix} for $c" >&2; \
            exit 1; \
        fi; \
    done

# ---- benchmark harness + samples ----
COPY benchmark.sh ./
RUN chmod +x benchmark.sh
COPY samples/JSON ./samples/JSON

COPY entrypoint.sh ./
RUN chmod +x entrypoint.sh

VOLUME /results
WORKDIR /results

ENTRYPOINT ["/app/entrypoint.sh"]
CMD ["HD", "grayscale", "crop"]
