use std::{io, path};

use crate::core::plan;

pub const SCHEMA: &str = r##"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "Plan check report",
  "type": "object",
  "additionalProperties": false,
  "required": ["schema_version", "file", "diagnostics"],
  "properties": {
    "schema_version": {"const": 1},
    "file": {"const": "PLAN.md"},
    "diagnostics": {"type": "array", "items": {"$ref": "#/$defs/diagnostic"}}
  },
  "$defs": {
    "diagnostic": {
      "type": "object",
      "additionalProperties": false,
      "required": ["code", "severity", "message", "line"],
      "properties": {
        "code": {"type": "string", "pattern": "^[a-z][a-z0-9_]*$"},
        "severity": {"const": "error"},
        "message": {"type": "string"},
        "line": {"anyOf": [{"type": "integer", "minimum": 1}, {"type": "null"}]}
      }
    }
  }
}"##;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(" could not read plan: {source}")]
    Read {
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Validation(#[from] plan::Error),
}

#[derive(serde::Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub line: Option<usize>,
    pub message: String,
    pub severity: &'static str,
}

#[derive(serde::Serialize)]
pub struct Report {
    pub diagnostics: Vec<Diagnostic>,
    pub file: &'static str,
    pub schema_version: u8,
}

pub fn report(result: &Result<Vec<plan::Diagnostic>, Error>) -> Report {
    let diagnostics = match result {
        Ok(issues) => issues
            .iter()
            .map(|issue| Diagnostic {
                code: issue.code,
                line: Some(issue.line),
                message: issue.message.clone(),
                severity: "error",
            })
            .collect(),
        Err(error) => {
            let code = match error {
                Error::Read { .. } => "read_error",
                Error::Validation(_) => "internal_error",
            };
            vec![Diagnostic {
                code,
                severity: "error",
                message: error.to_string().trim_start().to_string(),
                line: None,
            }]
        }
    };
    Report {
        schema_version: 1,
        file: "PLAN.md",
        diagnostics,
    }
}

#[tracing::instrument(skip(file))]
pub async fn run(file: &path::Path) -> Result<Vec<plan::Diagnostic>, Error> {
    let source = match tokio::fs::read_to_string(file).await {
        Ok(source) => source,
        Err(source) => return Err(Error::Read { source }),
    };
    let issues = plan::diagnostics(&source)?;
    Ok(issues)
}
