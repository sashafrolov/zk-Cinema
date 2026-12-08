use ark_bls12_381::{Bls12_381, Fr};
use ark_ec::{AffineRepr, CurveGroup};
use ark_ff::{PrimeField, UniformRand};
use ark_poly_commit::kzg10::VerifierKey;
use ark_serialize::CanonicalSerialize;
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};
use std::{env, process};

pub fn query_budget() -> usize {
    let mut args = env::args();
    let binary = args.next().unwrap();
    let Some(flag) = args.next() else {
        return 0;
    };
    if matches!(flag.as_str(), "-h" | "--help") {
        println!("Usage: {binary} [--query-budget <nonnegative integer>]");
        process::exit(0);
    }

    let budget = match flag.split_once('=') {
        Some(("--query-budget" | "--query_budget", value)) => value.parse::<usize>().ok(),
        None if matches!(flag.as_str(), "--query-budget" | "--query_budget") => {
            args.next().and_then(|value| value.parse::<usize>().ok())
        }
        _ => None,
    };
    match budget {
        Some(value) if args.next().is_none() && value.checked_add(1).is_some() => value,
        _ => {
            eprintln!("Usage: {binary} [--query-budget <nonnegative integer>]");
            process::exit(2);
        }
    }
}

pub fn sample_mask(query_budget: usize) -> Vec<Fr> {
    if query_budget == 0 {
        return Vec::new();
    }
    // The KZG commitment itself uses one evaluation of the mask.
    (0..=query_budget).map(|_| Fr::rand(&mut OsRng)).collect()
}

pub fn transcript_seed(
    circuit_commitment: &impl CanonicalSerialize,
    pcs_commitment: &impl CanonicalSerialize,
) -> [u8; 32] {
    let mut transcript = Vec::new();
    circuit_commitment
        .serialize_compressed(&mut transcript)
        .unwrap();
    pcs_commitment
        .serialize_compressed(&mut transcript)
        .unwrap();
    Sha256::digest(&transcript).into()
}

pub fn kzg_challenge(
    circuit_commitment: &impl CanonicalSerialize,
    pcs_commitment: &impl CanonicalSerialize,
    vk: &VerifierKey<Bls12_381>,
    valid_point: impl Fn(Fr) -> bool,
) -> Fr {
    let mut seed = transcript_seed(circuit_commitment, pcs_commitment);
    loop {
        let point = Fr::from_be_bytes_mod_order(&seed);
        if valid_point(point) && vk.h.mul_bigint(point.into_bigint()).into_affine() != vk.beta_h {
            return point;
        }
        seed = Sha256::digest(seed).into();
    }
}
