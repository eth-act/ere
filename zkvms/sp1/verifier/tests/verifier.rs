use bincode::error::DecodeError;
use ere_verifier_core::{
    ExitCode,
    codec::{Decode, Encode},
    zkVMVerifier,
};
use ere_verifier_sp1::{Error, SP1ProgramVk, SP1Proof, SP1Verifier};
use sp1_hypercube::PrimeField32;
use sp1_primitives::io::SP1PublicValues;

const PROGRAM_VK: &[u8] = include_bytes!("./fixtures/program_vk.bin");
const PROOF: &[u8] = include_bytes!("./fixtures/proof.bin");
const PUBLIC_VALUES: &[u8] = include_bytes!("./fixtures/public_values.bin");
const PANIC_PROOF: &[u8] = include_bytes!("./fixtures/panic_proof.bin");

#[test]
fn test_verifier() {
    let program_vk = Decode::decode_from_slice(PROGRAM_VK).unwrap();
    let verifier = SP1Verifier::new(program_vk);
    let proof = Decode::decode_from_slice(PROOF).unwrap();
    let public_values = verifier.verify(&proof).unwrap();
    assert_eq!(&*public_values, PUBLIC_VALUES);

    // Proof of non-zero exit code.
    let proof = SP1Proof::decode_from_slice(PANIC_PROOF).unwrap();
    let (exit_code, public_values) = verifier.verify_any_exit_code(&proof).unwrap();
    assert_eq!(exit_code, ExitCode(1));
    assert!(public_values.is_empty());
}

#[test]
fn test_codec_roundtrip() {
    let program_vk = SP1ProgramVk::decode_from_slice(PROGRAM_VK).unwrap();
    assert_eq!(program_vk.encode_to_vec().unwrap(), PROGRAM_VK);
    let proof = SP1Proof::decode_from_slice(PROOF).unwrap();
    assert_eq!(proof.encode_to_vec().unwrap(), PROOF);
}

#[test]
fn test_invalid_program_vk_decode() {
    let len = PROGRAM_VK.len();

    let truncated = &PROGRAM_VK[..len - 1];
    let err = SP1ProgramVk::decode_from_slice(truncated).unwrap_err();
    assert!(matches!(
        err,
        Error::InvalidProgramVkLength { expected, got } if expected == len && got == len - 1
    ));

    let mut extended = PROGRAM_VK.to_vec();
    extended.push(0xFF);
    let err = SP1ProgramVk::decode_from_slice(&extended).unwrap_err();
    assert!(matches!(
        err,
        Error::InvalidProgramVkLength { expected, got } if expected == len && got == len + 1
    ));

    // Non-canonical field element
    let mut non_canonical = PROGRAM_VK.to_vec();
    non_canonical[len - 4..].copy_from_slice(&u32::MAX.to_be_bytes());
    let err = SP1ProgramVk::decode_from_slice(&non_canonical).unwrap_err();
    assert!(matches!(err, Error::NonCanonicalProgramVk));

    // Bit above the eight field elements
    let mut non_canonical = PROGRAM_VK.to_vec();
    non_canonical[0] |= 0x80;
    let err = SP1ProgramVk::decode_from_slice(&non_canonical).unwrap_err();
    assert!(matches!(err, Error::NonCanonicalProgramVk));
}

#[test]
fn test_invalid_proof_decode() {
    let truncated = &PROOF[..PROOF.len() - 1];
    let err = SP1Proof::decode_from_slice(truncated).unwrap_err();
    assert!(matches!(err, DecodeError::UnexpectedEnd { .. }));

    let mut extended = PROOF.to_vec();
    extended.push(0xFF);
    let err = SP1Proof::decode_from_slice(&extended).unwrap_err();
    assert!(matches!(
        err,
        DecodeError::Other("trailing bytes after decoded value")
    ));

    // Length prefix above the size limit
    let mut oversized = 3u32.to_le_bytes().to_vec();
    oversized.extend_from_slice(&211_946_530_762_463_256u64.to_le_bytes());
    let err = SP1Proof::decode_from_slice(&oversized).unwrap_err();
    assert!(matches!(err, DecodeError::LimitExceeded));

    // Non-canonical field element
    let non_canonical = proof_bytes_with_aliased_field_element();
    let err = SP1Proof::decode_from_slice(&non_canonical).unwrap_err();
    assert!(matches!(err, DecodeError::Other("non-canonical encoding")));
}

#[test]
fn test_invalid_proof_verify() {
    let program_vk = Decode::decode_from_slice(PROGRAM_VK).unwrap();
    let verifier = SP1Verifier::new(program_vk);

    // Unexpected public values
    let proof = proof_with_unexpected_public_values();
    let err = verifier.verify(&proof).unwrap_err();
    assert!(matches!(err, Error::Verify(_)));

    // Invalid merkle proof
    let proof = proof_with_invalid_merkle_path();
    let err = verifier.verify(&proof).unwrap_err();
    assert!(matches!(err, Error::Verify(_)));

    // Unexpected program vk
    let proof = SP1Proof::decode_from_slice(PROOF).unwrap();
    let err = verifier_with_unexpected_program_vk()
        .verify(&proof)
        .unwrap_err();
    assert!(matches!(err, Error::Verify(_)));

    // Non-zero exit code
    let proof = SP1Proof::decode_from_slice(PANIC_PROOF).unwrap();
    let err = verifier.verify(&proof).unwrap_err();
    assert!(matches!(err, Error::ExecutionFailed(1)));

    // Unexpected SP1 version
    let mut proof = SP1Proof::decode_from_slice(PROOF).unwrap();
    proof.0.sp1_version = "v6.1.1".to_string();
    let err = verifier.verify(&proof).unwrap_err();
    assert!(matches!(err, Error::UnexpectedSp1Version));
}

fn proof_with_unexpected_public_values() -> SP1Proof {
    let mut proof = SP1Proof::decode_from_slice(PROOF).unwrap();
    let mut bytes = proof.0.public_values.to_vec();
    bytes[0] ^= 0xFF;
    proof.0.public_values = SP1PublicValues::from(&bytes);
    proof
}

fn proof_with_invalid_merkle_path() -> SP1Proof {
    let mut proof = SP1Proof::decode_from_slice(PROOF).unwrap();
    let Some(compress) = proof.0.proof.try_as_compressed_mut() else {
        panic!("expected Compressed proof");
    };
    compress.vk_merkle_proof.path[0][0] = halve_plus_two(compress.vk_merkle_proof.path[0][0]);
    proof
}

fn verifier_with_unexpected_program_vk() -> SP1Verifier {
    let mut program_vk = SP1ProgramVk::decode_from_slice(PROGRAM_VK).unwrap();
    program_vk.0[0] = halve_plus_two(program_vk.0[0]);
    SP1Verifier::new(program_vk)
}

fn halve_plus_two<F: PrimeField32>(value: F) -> F {
    value.halve() + F::two()
}

fn proof_bytes_with_aliased_field_element() -> Vec<u8> {
    const KOALABEAR_MODULUS: u32 = 0x7F00_0001;

    let proof = SP1Proof::decode_from_slice(PROOF).unwrap();
    let Some(compress) = proof.0.proof.try_as_compressed_ref() else {
        unreachable!()
    };
    let bytes = compress
        .vk_merkle_proof
        .path
        .iter()
        .flatten()
        .map(|value| value.as_canonical_u32().to_le_bytes())
        .find(|bytes| subslice_positions(PROOF, bytes).count() == 1)
        .unwrap();
    let offset = subslice_positions(PROOF, &bytes).next().unwrap();

    let value = u32::from_le_bytes(PROOF[offset..offset + 4].try_into().unwrap());
    let aliased = value.checked_add(KOALABEAR_MODULUS).unwrap();

    let mut proof_aliased = PROOF.to_vec();
    proof_aliased[offset..offset + 4].copy_from_slice(&aliased.to_le_bytes());
    assert_ne!(PROOF, proof_aliased);
    proof_aliased
}

fn subslice_positions(haystack: &[u8], needle: &[u8]) -> impl Iterator<Item = usize> {
    haystack
        .windows(needle.len())
        .enumerate()
        .filter_map(move |(i, subslice)| (subslice == needle).then_some(i))
}
