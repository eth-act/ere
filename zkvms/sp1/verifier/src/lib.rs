#![cfg_attr(not(test), warn(unused_crate_dependencies))]

mod error;
mod program_vk;
mod proof;
mod verifier;

pub use ere_verifier_core::*;

pub use crate::{
    error::Error,
    program_vk::SP1ProgramVk,
    proof::SP1Proof,
    verifier::{SP1_CIRCUIT_VERSION, SP1Verifier, extract_exit_code},
};

export_c_verifier!(sp1, SP1Verifier);
