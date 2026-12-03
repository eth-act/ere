#![cfg_attr(not(any(test, feature = "cli")), warn(unused_crate_dependencies))]

mod error;
mod rust_rv64ima;
mod rust_rv64ima_customized;

pub use ere_compiler_core::*;

pub use crate::{
    error::Error, rust_rv64ima::ZiskRustRv64ima, rust_rv64ima_customized::ZiskRustRv64imaCustomized,
};
