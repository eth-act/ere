use std::io;

use ere_verifier_core::{
    codec::{Decode, Encode},
    zkVMVerifier,
};
use ere_verifier_openvm::{Error, OpenVMProgramVk, OpenVMProof, OpenVMVerifier};
use openvm_stark_sdk::{
    config::baby_bear_poseidon2::{DIGEST_SIZE, F},
    openvm_stark_backend::p3_field::PrimeCharacteristicRing,
};
use openvm_verify_stark_host::error::VerifyStarkError;

const PROGRAM_VK: &[u8] = include_bytes!("./fixtures/program_vk.bin");
const PROOF: &[u8] = include_bytes!("./fixtures/proof.bin");
const PUBLIC_VALUES: &[u8] = include_bytes!("./fixtures/public_values.bin");

#[test]
fn test_verifier() {
    let program_vk = Decode::decode_from_slice(PROGRAM_VK).unwrap();
    let verifier = OpenVMVerifier::new(program_vk);
    let proof = Decode::decode_from_slice(PROOF).unwrap();
    let public_values = verifier.verify(&proof).unwrap();
    assert_eq!(&*public_values, PUBLIC_VALUES);
}

#[test]
fn test_codec_roundtrip() {
    let program_vk = OpenVMProgramVk::decode_from_slice(PROGRAM_VK).unwrap();
    assert_eq!(program_vk.encode_to_vec().unwrap(), PROGRAM_VK);
    let proof = OpenVMProof::decode_from_slice(PROOF).unwrap();
    assert_eq!(proof.encode_to_vec().unwrap(), PROOF);
}

#[test]
fn test_invalid_program_vk_decode() {
    let len = PROGRAM_VK.len();

    let truncated = &PROGRAM_VK[..len - 1];
    let err = OpenVMProgramVk::decode_from_slice(truncated).unwrap_err();
    assert!(matches!(
        err,
        Error::InvalidProgramVkLength { expected, got } if expected == len && got == len - 1
    ));

    let mut extended = PROGRAM_VK.to_vec();
    extended.push(0xFF);
    let err = OpenVMProgramVk::decode_from_slice(&extended).unwrap_err();
    assert!(matches!(
        err,
        Error::InvalidProgramVkLength { expected, got } if expected == len && got == len + 1
    ));

    // Non-canonical field element
    let mut non_canonical = PROGRAM_VK.to_vec();
    non_canonical[..4].copy_from_slice(&u32::MAX.to_le_bytes());
    let err = OpenVMProgramVk::decode_from_slice(&non_canonical).unwrap_err();
    assert!(matches!(err, Error::NonCanonicalProgramVk));
}

#[test]
fn test_invalid_proof_decode() {
    let truncated = &PROOF[..PROOF.len() - 1];
    let Error::DecodeProof(err) = OpenVMProof::decode_from_slice(truncated).unwrap_err() else {
        unreachable!()
    };
    assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);

    let mut extended = PROOF.to_vec();
    extended.push(0xFF);
    let Error::DecodeProof(err) = OpenVMProof::decode_from_slice(&extended).unwrap_err() else {
        unreachable!()
    };
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    assert_eq!(err.to_string(), "trailing bytes after decoded value");

    // Proof above the size limit
    let mut oversized = PROOF.to_vec();
    oversized.resize(3 * 1024 * 1024 + 1, 0);
    let err = OpenVMProof::decode_from_slice(&oversized).unwrap_err();
    assert!(matches!(err, Error::DecodeLimitExceeded { .. }));

    // Non-canonical field element
    let mut proof = PROOF.to_vec();
    proof[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
    let Error::DecodeProof(err) = OpenVMProof::decode_from_slice(&proof).unwrap_err() else {
        unreachable!()
    };
    assert_eq!(err.kind(), io::ErrorKind::Other);
    assert!(err.to_string().contains("F >= F::ORDER_U32"));

    // Unexpected number of AIRs
    let mut proof = PROOF.to_vec();
    proof[4 + 4 * DIGEST_SIZE] += 1;
    let Error::DecodeProof(err) = OpenVMProof::decode_from_slice(&proof).unwrap_err() else {
        unreachable!()
    };
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    assert!(err.to_string().contains("trace_vdata length"));

    // Batch sumcheck round count above the key with zero round width
    let num_airs = u32::from_le_bytes(PROOF[4 + 4 * DIGEST_SIZE..][..4].try_into().unwrap());
    let mut proof = PROOF[..8 + 4 * DIGEST_SIZE].to_vec();
    proof.resize(proof.len() + num_airs.div_ceil(8) as usize + 36, 0);
    proof.extend_from_slice(&u32::MAX.to_le_bytes());
    proof.extend_from_slice(&0u32.to_le_bytes());
    let Error::DecodeProof(err) = OpenVMProof::decode_from_slice(&proof).unwrap_err() else {
        unreachable!()
    };
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    assert!(
        err.to_string()
            .contains("batch sumcheck_round_polys length")
    );
}

#[test]
fn test_invalid_proof_verify() {
    let program_vk = Decode::decode_from_slice(PROGRAM_VK).unwrap();
    let verifier = OpenVMVerifier::new(program_vk);

    // Unexpected public values
    let proof = proof_with_unexpected_public_values();
    let err = verifier.verify(&proof).unwrap_err();
    assert!(matches!(
        err,
        Error::Verify(VerifyStarkError::UserPvsVerificationFailure(_)),
    ));

    // Invalid merkle proof
    let proof = proof_with_invalid_merkle_path();
    let err = verifier.verify(&proof).unwrap_err();
    assert!(matches!(
        err,
        Error::Verify(VerifyStarkError::StarkVerificationFailure(_)),
    ));

    // Unexpected program vk
    let proof = OpenVMProof::decode_from_slice(PROOF).unwrap();
    let err = verifier_with_unexpected_program_vk()
        .verify(&proof)
        .unwrap_err();
    assert!(matches!(
        err,
        Error::Verify(VerifyStarkError::AppExeCommitMismatch { .. }),
    ));
}

fn proof_with_unexpected_public_values() -> OpenVMProof {
    let mut proof = OpenVMProof::decode_from_slice(PROOF).unwrap();
    proof.0.user_pvs_proof.public_values[0] += F::from_u32(1);
    proof
}

fn proof_with_invalid_merkle_path() -> OpenVMProof {
    let mut proof = OpenVMProof::decode_from_slice(PROOF).unwrap();
    let value = &mut proof.0.inner.whir_proof.codeword_merkle_proofs[0][0][0][0];
    *value = value.halve() + F::TWO;
    proof
}

fn verifier_with_unexpected_program_vk() -> OpenVMVerifier {
    let mut program_vk = OpenVMProgramVk::decode_from_slice(PROGRAM_VK).unwrap();
    program_vk.0[0] += F::ONE;
    OpenVMVerifier::new(program_vk)
}
