use std::io::{self, Cursor};

use ere_verifier_core::codec::{Decode, Encode};
use openvm_circuit::system::memory::merkle::public_values::UserPublicValuesProof;
use openvm_stark_sdk::{
    config::baby_bear_poseidon2::BabyBearPoseidon2Config as SC,
    openvm_stark_backend::{
        codec::{self as stark_backend_codec, Decode as _},
        proof::Proof,
    },
};
use openvm_verify_stark_host::{VmStarkProof, deferral::DeferralMerkleProofs};

use crate::{Error, verifier::vk::AGG_VK};

/// Upper bound on the length of an encoded proof, above the largest proof that the shape limits of
/// the aggregation key permit, which measures about 2.4 MB.
const MAX_PROOF_BYTES: usize = 3 * 1024 * 1024;

/// Proof produced by the OpenVM host prover, wrapping the upstream [`VmStarkProof`].
///
/// Encoded via the [`openvm_stark_sdk::openvm_stark_backend::codec`]. Decoding rejects an input
/// longer than `MAX_PROOF_BYTES`, an inner STARK proof above the shape limits of the aggregation
/// key, and trailing bytes.
#[derive(Clone, Debug)]
pub struct OpenVMProof(pub VmStarkProof);

impl OpenVMProof {
    pub fn new(inner: VmStarkProof) -> Self {
        Self(inner)
    }
}

impl Encode for OpenVMProof {
    type Error = Error;

    fn encode_to_vec(&self) -> Result<Vec<u8>, Self::Error> {
        Ok(stark_backend_codec::Encode::encode_to_vec(&self.0)?)
    }
}

impl Decode for OpenVMProof {
    type Error = Error;

    fn decode_from_slice(slice: &[u8]) -> Result<Self, Self::Error> {
        // The parts after the inner STARK proof have no limit other than the length of the input.
        if slice.len() > MAX_PROOF_BYTES {
            return Err(Error::DecodeLimitExceeded {
                limit: MAX_PROOF_BYTES,
                got: slice.len(),
            });
        }
        let mut reader = Cursor::new(slice);
        let proof = decode_vm_stark_proof(&mut reader)?;
        if (reader.position() as usize) != slice.len() {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "trailing bytes after decoded value",
            ))?;
        }
        Ok(Self(proof))
    }
}

/// Decodes a [`VmStarkProof`] as its upstream `Decode` does, but decodes the inner STARK proof
/// with `Proof::decode_using_vk` against the aggregation key.
///
/// Copied from <https://github.com/openvm-org/openvm/blob/v2.x.0-preview.2/crates/verify/src/lib.rs#L58-L75>.
fn decode_vm_stark_proof<R: io::Read>(reader: &mut R) -> io::Result<VmStarkProof> {
    let inner = Proof::<SC>::decode_using_vk(&AGG_VK.inner, reader)?;
    let user_pvs_proof = UserPublicValuesProof::decode::<SC, _>(reader)?;
    let deferral_merkle_proofs = if u8::decode(reader)? != 0 {
        Some(DeferralMerkleProofs::decode(reader)?)
    } else {
        None
    };
    Ok(VmStarkProof {
        inner,
        user_pvs_proof,
        deferral_merkle_proofs,
    })
}

ere_verifier_core::codec::impl_try_from_bytes_by_decode!(OpenVMProof);
ere_verifier_core::codec::impl_try_into_bytes_by_encode!(OpenVMProof);
