if [ $# -ne 1 ]; then
    echo "Usage: ./prover.sh <circuit_name>"
    exit 1
fi

CIRCUIT_NAME=$1
CIRCUIT_DIR=$(readlink -f ./output/compiled_circuit/compiled_${CIRCUIT_NAME})
WITNESS="${CIRCUIT_DIR}/${CIRCUIT_NAME}_witness.wtns"
# override with the RAPIDSNARK env var, e.g. from Docker; falls back to snarkjs below if unset/missing
RAPIDSNARK="${RAPIDSNARK:-/home/element_no_88/HyperVerITAS/comparisons/rapidsnark/package/bin/prover}"

cd output/snarkjs_circuit/${CIRCUIT_NAME}

if [ -f "$RAPIDSNARK" ]; then
    ${RAPIDSNARK} circuit_final.zkey ${WITNESS} proof.json public.json
else
    echo "RapidSnark not found, using snarkjs instead."
    snarkjs groth16 prove circuit_final.zkey ${WITNESS} proof.json public.json
fi
