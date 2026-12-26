//! What describes a call of a plugin's page.

use crate::codec::Normalize;
use crate::schema::Schema;

/// One call a plugin's page may make of fdash (frame protocol 2).
#[derive(Debug)]
pub struct FrameCall {
    pub name: &'static str,
    pub params: &'static Schema,
    pub result: &'static Schema,
    /// Checks a result and leaves out what the call does not say.
    pub normalize_result: Normalize,
}
