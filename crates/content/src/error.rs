//! Errors from parsing and checking content.

use std::fmt;

/// Why content failed to load or failed its consistency checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentError {
    /// A data file is not valid RON for its expected type.
    Parse { file: &'static str, message: String },
    /// Two entries of one kind share an id.
    DuplicateId { kind: &'static str, id: String },
    /// An entry refers to an id that does not exist.
    UnknownReference { kind: &'static str, id: String, referenced_by: String },
    /// The data parses but breaks a rule (tiers, levels, abilities, cycles, ...).
    Invalid(String),
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { file, message } => write!(f, "cannot parse {file}: {message}"),
            Self::DuplicateId { kind, id } => write!(f, "duplicate {kind} id `{id}`"),
            Self::UnknownReference { kind, id, referenced_by } => {
                write!(f, "{referenced_by} refers to unknown {kind} `{id}`")
            }
            Self::Invalid(message) => write!(f, "invalid content: {message}"),
        }
    }
}

impl std::error::Error for ContentError {}
