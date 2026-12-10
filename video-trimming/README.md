This directory contains the code for the polynomial commitment-based signatures described in Section 6
of our paper. This directory contains files implementing different variants of the signature scheme 
for multilinear and univariate polynomials.

`outsourced_signature_benchmarks` produces the data for Figure 5 in the paper.
These 4 files produce the data for Tables 3 and 4 in the paper:
- `video_trimming_demo.rs`
- `video_trimming_demo_multi.rs`
- `sumcheck_redactable_signatures.rs`
- `merkle_tree_redactable_signatures.rs`

The Merkle baseline run by `run_benchmarks.sh` (`merkle_tree_trimming.rs`) and
the synthetic baseline (`merkle_tree_redactable_signatures.rs`) both use
Poseidon1 for leaf hashing and internal-node compression. They match the
Poseidon1 comparison arm in `outsourced_signature_benchmarks.rs`: BabyBear,
width 16, exponent 7, eight full rounds and 22 partial rounds, with sponge
rate 8 and an eight-field-element digest.
The shared `poseidon1_merkle` module supplies an adapter for Plonky3 0.2's
scalar-only BabyBear MDS: each packed lane uses that same matrix while S-box
evaluation stays packed. Merkle timing therefore includes this MDS adapter.

The synthetic baseline defaults to 360x240 and 50 reference frames. Use its
`--width`, `--height`, and `--frames` flags for other sizes; 10 seconds of
720p video at 30 fps corresponds to 1280x720 and 300 frames:

```sh
cargo run --release --bin merkle_tree_redactable_signatures -- \
  --width 1280 --height 720 --frames 300
```

This runner needs no input files and retains its original synthetic byte
encoding (one byte per pixel, stored as one BabyBear element). It opens the
zero-based frame range 10..=40, clamped to the last frame for short inputs.
The file-based `merkle_tree_trimming` runner separately uses 1280x720 and
250 frames (10 seconds at 25 fps) from `../demo/decomposed_frames`, packing
three channel bytes per BabyBear element.

Run the benchmarks for this section with `./run_benchmarks.sh`. Note that this may require Rust nightly.
