#![cfg_attr(not(test), warn(unused_crate_dependencies))]

pub mod compiler;
pub mod zkvm;

pub use crate::{compiler::CompilerKind, zkvm::zkVMKind};
