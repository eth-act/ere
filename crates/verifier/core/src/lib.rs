pub mod ffi;
mod public_values;
mod verifier;

pub use ere_codec as codec;

pub use crate::{
    public_values::PublicValues,
    verifier::{ExitCode, zkVMVerifier},
};
