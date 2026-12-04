use core::{
    error::Error,
    fmt::{self, Display, Formatter},
};

use strum::{Display, EnumIter, EnumString, FromRepr, IntoEnumIterator, IntoStaticStr};

/// zkVM kind supported in Ere.
#[allow(non_camel_case_types)]
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, EnumIter, EnumString, IntoStaticStr, Display, FromRepr,
)]
#[repr(u8)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(into = "String", try_from = "String")
)]
#[strum(
    ascii_case_insensitive,
    serialize_all = "lowercase",
    parse_err_fn = ParseError::from,
    parse_err_ty = ParseError
)]
pub enum zkVMKind {
    OpenVM,
    SP1,
    Zisk,
    LambdaVM,
    Pico,
}

impl zkVMKind {
    pub fn iter() -> impl Iterator<Item = Self> {
        <Self as IntoEnumIterator>::iter()
    }

    pub fn from_u8(repr: u8) -> Option<Self> {
        Self::from_repr(repr)
    }

    pub fn as_u8(&self) -> u8 {
        *self as u8
    }

    pub fn as_u32(&self) -> u32 {
        self.as_u8() as u32
    }

    pub fn as_str(&self) -> &'static str {
        self.into()
    }

    pub fn name(&self) -> &'static str {
        self.as_str()
    }

    /// Returns the SDK version of the zkVM. A test checks it against the lock of the zkVM
    /// workspace.
    pub fn sdk_version(&self) -> &'static str {
        match self {
            Self::OpenVM => "v2.x.0-preview.2",
            Self::SP1 => "v6.10.0",
            Self::Zisk => "v1.4.0-alpha",
            Self::LambdaVM => "v0.1.0",
            Self::Pico => "v3.1.5",
        }
    }
}

impl From<zkVMKind> for String {
    fn from(value: zkVMKind) -> Self {
        value.as_str().to_string()
    }
}

impl TryFrom<String> for zkVMKind {
    type Error = ParseError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParseError(String);

impl From<&str> for ParseError {
    fn from(s: &str) -> Self {
        Self(s.to_string())
    }
}

impl Display for ParseError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let unsupported = &self.0;
        let supported = Vec::from_iter(zkVMKind::iter().map(|k| k.as_str())).join(", ");
        write!(
            f,
            "Unsupported zkVM kind `{unsupported}`, expect one of [{supported}]",
        )
    }
}

impl Error for ParseError {}

#[cfg(test)]
mod tests {
    use ere_util_build::{detect_dep_version, workspace};

    use crate::zkvm::{ParseError, zkVMKind};

    #[test]
    fn parse_zkvm_kind() {
        // Valid
        for (ss, kind) in [
            (["openvm", "OpenVM"], zkVMKind::OpenVM),
            (["sp1", "SP1"], zkVMKind::SP1),
            (["zisk", "Zisk"], zkVMKind::Zisk),
            (["lambdavm", "LambdaVM"], zkVMKind::LambdaVM),
            (["pico", "Pico"], zkVMKind::Pico),
        ] {
            ss.iter().for_each(|s| assert_eq!(s.parse(), Ok(kind)));
            assert_eq!(kind.as_str(), ss[0]);
        }

        // Invalid
        assert_eq!("xxx".parse::<zkVMKind>(), Err(ParseError::from("xxx")));
        assert_eq!(
            ParseError::from("xxx").to_string(),
            "Unsupported zkVM kind `xxx`, expect one of \
                        [openvm, sp1, zisk, lambdavm, pico]"
                .to_string()
        );
    }

    #[test]
    fn sdk_version() {
        let workspace = workspace().unwrap();
        for (kind, cargo_lock, crate_name, dep_name) in [
            (
                zkVMKind::OpenVM,
                "zkvms/openvm/Cargo.lock",
                "ere-platform-openvm",
                "openvm",
            ),
            (
                zkVMKind::SP1,
                "zkvms/sp1/Cargo.lock",
                "ere-verifier-sp1",
                "sp1-verifier",
            ),
            (
                zkVMKind::Zisk,
                "zkvms/zisk/Cargo.lock",
                "ere-verifier-zisk",
                "zisk-verifier",
            ),
            (
                zkVMKind::LambdaVM,
                "zkvms/lambdavm/Cargo.lock",
                "ere-verifier-lambdavm",
                "lambda-vm-prover",
            ),
            (
                zkVMKind::Pico,
                "zkvms/pico/Cargo.lock",
                "ere-verifier-pico",
                "pico-verifier",
            ),
        ] {
            assert_eq!(
                kind.sdk_version(),
                detect_dep_version(&workspace.join(cargo_lock), crate_name, dep_name),
                "{kind}"
            );
        }
    }
}
