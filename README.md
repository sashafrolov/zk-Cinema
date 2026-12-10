# zk-Cinema Paper Code
This repository contains the paper code for our paper, zk-Cinema.

As a standard disclaimer, this is research code, and it is not ready for production usage.

The main test video for this paper is the 720*1280 version of "Big Buck Bunny". We downloaded it from [this website](https://download.blender.org/peach/bigbuckbunny_movies/big_buck_bunny_720p_h264.mov). The URLs for our test videos are in `video_representation_experiments`.

This is a description of what's in each subdirectory:
- `demo`: Stores test video decomposed into frames for certain benchmarks.
- `monorepo`: Contains reproduction scripts/Docker containers for generating baseline performance results (used for Table 5 in the paper).
- `neutronnova_implementation`: Contains the main implementation of our paper's system in the NeutronNova proof system.
- `noir-video-editing`: A prior implementation of our paper's system using the Noir/Barretenberg system. The `naive_convolution_baseline` contains the scripts we used to get Noir-related numbers for Table 1.
- `scripts`: Miscellaneous scripts we used during the experimentation phase of this paper. This includes the code we used to check the gaps between our edit implementations and FFmpeg's.
- `spartan-experiments`: Experiments with Freivalds' algorithm and naive convolutions used for Table 1.
- `video-representation-experiments`: Scripts for generating estimated SFVR performance improvement.
- `video-signature-verification`: Code related to interpolating polynomials representing videos in-circuit.
- `video-trimming`: Code related to (redactable) signatures and outsourced PCS benchmarks.

# Acknowledgements
- `neutronnova_implementation` is a fork of Microsoft's `vega-prover` (formerly known as Spartan2).
- `spartan-experiments` also uses an old version of Microsoft's `vega-prover`/`Spartan2` repository.
- `neutronnova_implementation` also uses the codebase from the paper [Scribe](https://eprint.iacr.org/2024/1970).
- `noir-video-editing` uses the Noir/Barretenberg programming environments. 
