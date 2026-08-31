#!/bin/bash

# Compile, generate inputs, prove and verify the video_masking circuit.
# Run from the video_masking directory as `./scripts/compile_and_run.sh`.

set -e

echo -e "\033[0;32m===== Generating inputs =====\033[0m"
python3 ./scripts/generate_inputs.py

echo -e "\033[0;32m===== Executing circuit (witness) =====\033[0m"
nargo execute > /dev/null 2>&1

# Generate VK once (only if it doesn't exist yet or the circuit has changed).
if [ ! -f ./target/vk ]; then
    echo -e "\033[0;32m===== Generating VK (one-time setup) =====\033[0m"
    bb write_vk -b ./target/video_masking.json -o ./target -c $HOME/.bb-crs
fi

echo -e "\033[0;32m===== Timing proof generation =====\033[0m"
time bb prove -b ./target/video_masking.json -w ./target/video_masking.gz -o ./target --vk_path ./target/vk -c $HOME/.bb-crs

echo -e "\033[0;32m===== Timing verification =====\033[0m"
time bb verify -p ./target/proof -k ./target/vk -i ./target/public_inputs -c $HOME/.bb-crs
