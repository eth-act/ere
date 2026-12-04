#![cfg_attr(not(test), warn(unused_crate_dependencies))]

mod error;
mod program_vk;
mod proof;
mod verifier;

pub use ere_verifier_core::*;

pub use crate::{
    error::Error,
    program_vk::LambdaVMProgramVk,
    proof::LambdaVMProof,
    verifier::{BLOWUP_FACTOR, LambdaVMVerifier},
};

export_c_verifier!(lambdavm, LambdaVMVerifier);
