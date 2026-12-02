//! A verb's answer as the command line prints it.

use std::fmt::Display;

use anyhow::Result;
use serde::Serialize;

/// A report as lines, or as one JSON object with `json`.
pub fn said<T: Display + Serialize>(report: &T, json: bool) -> Result<String> {
    Ok(match json {
        true => serde_json::to_string(report)?,
        false => report.to_string(),
    })
}
