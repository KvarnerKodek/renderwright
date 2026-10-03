use serde::{Deserialize, Serialize};

/// The wire format the import/parity CLI emits for one screen at one breakpoint.
/// Both renderwright and sentinel/renderwright build against this shape, agreed
/// in `crates/render/tests/contract_fixture.rs` before either side used it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParityReport {
    pub screen: String,
    pub breakpoint: String,
    pub score: f64,
    pub diffs: Vec<ParityDiff>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ParityDiff {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
