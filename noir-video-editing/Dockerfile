#   Build:  docker build -t noir-video-editing .
#           (run from the noir-video-editing/ directory)
#   Run:    docker run --rm -it noir-video-editing        # interactive shell

FROM ubuntu:24.04

ARG NARGO_VERSION=1.0.0-beta.15
ARG BB_VERSION=3.0.0-nightly.20251104

ENV DEBIAN_FRONTEND=noninteractive \
    HOME=/root \
    PATH=/root/.cargo/bin:/root/.nargo/bin:/root/.bb:/usr/local/bin:/usr/bin:/bin

# ── System dependencies ──────────────────────────────────────────────────────
#   build-essential/pkg-config/libssl-dev : build the Rust crates
#   ffmpeg                                 : video decomposition + gblur scripts
#   libgl1/libglib2.0-0                    : OpenCV (cv2) runtime
#   libstdc++6/libgomp1                    : bb (Barretenberg) runtime
#   jq                                     : used by bbup version resolution
RUN apt-get update && apt-get install -y --no-install-recommends \
        curl bash git ca-certificates jq \
        build-essential pkg-config libssl-dev \
        python3 python3-pip \
        ffmpeg libgl1 libglib2.0-0 \
        libstdc++6 libgomp1 \
    && rm -rf /var/lib/apt/lists/*

# ── Python packages (tomllib is stdlib on 3.12; tomli_w for writing) ─────────
RUN pip3 install --no-cache-dir --break-system-packages \
        opencv-python numpy tomli-w

# ── Rust toolchain ───────────────────────────────────────────────────────────
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y \
    && rustc --version && cargo --version

# ── Noir (nargo) + Barretenberg (bb), pinned ─────────────────────────────────
RUN curl -L https://raw.githubusercontent.com/noir-lang/noirup/main/install | bash \
    && noirup --version ${NARGO_VERSION}
RUN curl -L https://raw.githubusercontent.com/AztecProtocol/aztec-packages/master/barretenberg/bbup/install | bash \
    && bbup --version ${BB_VERSION}

# bb requires the --crs_path directory to exist before first use.
RUN mkdir -p /root/.bb-crs

# ── Project ──────────────────────────────────────────────────────────────────
WORKDIR /work
COPY . /work/noir-video-editing

RUN cat > /work/Cargo.toml <<'EOF'
[workspace]
members = ["noir-video-editing/freivalds_vector_generator",
  "noir-video-editing/generate_freivalds_inputs"
]
resolver = "2"

[workspace.package]
version = "1.1.0"
edition = "2021"

[workspace.dependencies]
alloy-sol-types = "0.8.22"
EOF

# ── Build the Rust crates (slow: pulls ark-bn254 etc.) ───────────────────────
RUN cargo build --release --manifest-path /work/Cargo.toml

# ── Smoke-test the full toolchain at build time ──────────────────────────────
RUN nargo --version \
    && bb --version \
    && cargo --version \
    && python3 -c "import cv2, numpy, tomli_w; print('python deps ok')"

WORKDIR /work/noir-video-editing
CMD ["bash"]
