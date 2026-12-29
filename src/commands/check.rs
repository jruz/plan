use crate::utils::phase_id;
use std::{io, path};

use crate::core::plan;

pub const SCHEMA: &str = r##"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "Plan check report",
  "type": "object",
  "additionalProperties": false,
  "required": ["schema_version", "file", "reviewer", "diagnostics"],
  "properties": {
    "schema_version": {"const": 4},
    "reviewer": {"enum": ["human", "orchestrator", "agent", null]},
    "file": {"const": "PLAN.md"},
    "diagnostics": {"type": "array", "items": {"$ref": "#/$defs/diagnostic"}}
  },
  "$defs": {
    "diagnostic": {
      "oneOf": [
        {"$ref": "#/$defs/generic"},
        {"$ref": "#/$defs/missing"}
      ]
    },
    "missing": {
      "type": "object",
      "additionalProperties": false,
      "required": ["code", "missing", "locations"],
      "properties": {
        "code": {"const": "missing_required_criteria"},
        "missing": {"type": "array", "minItems": 1, "uniqueItems": true, "items": {"type": "string", "minLength": 1}},
        "locations": {"type": "array", "minItems": 1, "items": {"type": "object", "additionalProperties": false, "required": ["phase", "line"], "properties": {"phase": {"oneOf": [{"type":"integer","minimum":1},{"type":"string","pattern":"^[1-9][0-9]*[.][1-9][0-9]*$"}]}, "line": {"type": "integer", "minimum": 1}}}}
      }
    },
    "generic": {
      "type": "object",
      "additionalProperties": false,
      "required": ["code", "severity", "message", "line"],
      "properties": {
        "code": {"type": "string", "pattern": "^[a-z][a-z0-9_]*$", "not": {"const": "missing_required_criteria"}},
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
#[serde(untagged)]
pub enum Diagnostic<'report> {
    Generic {
        code: &'static str,
        line: Option<usize>,
        message: String,
        severity: &'static str,
    },
    Missing {
        code: &'static str,
        missing: &'report [&'static str],
        locations: &'report [plan::Location],
    },
}

#[derive(serde::Serialize)]
pub struct Report<'report> {
    pub diagnostics: Vec<Diagnostic<'report>>,
    pub file: &'static str,
    pub reviewer: Option<plan::Reviewer>,
    pub schema_version: u8,
}

type Checked = (Option<plan::Reviewer>, Vec<plan::Diagnostic>);

pub fn report(result: &Result<Checked, Error>) -> Report<'_> {
    let diagnostics = match result {
        Ok((_, issues)) => issues
            .iter()
            .map(|issue| match issue {
                plan::Diagnostic::Generic {
                    code,
                    line,
                    message,
                } => Diagnostic::Generic {
                    code,
                    line: Some(*line),
                    message: message.clone(),
                    severity: "error",
                },
                plan::Diagnostic::Missing { missing, locations } => Diagnostic::Missing {
                    code: "missing_required_criteria",
                    missing,
                    locations,
                },
            })
            .collect(),
        Err(error) => {
            let code = match error {
                Error::Read { .. } => "read_error",
                Error::Validation(_) => "internal_error",
            };
            vec![Diagnostic::Generic {
                code,
                severity: "error",
                message: error.to_string().trim_start().to_string(),
                line: None,
            }]
        }
    };
    Report {
        schema_version: 4,
        reviewer: if let Ok((reviewer, _)) = result {
            *reviewer
        } else {
            None
        },
        file: "PLAN.md",
        diagnostics,
    }
}

pub fn diagnostic_text(issue: plan::Diagnostic) -> String {
    match issue {
        plan::Diagnostic::Generic { line, message, .. } => format!("PLAN.md:{line}: {message}"),
        plan::Diagnostic::Missing { missing, locations } => {
            let phases = phase_ranges(&locations);
            let label = if locations.len() == 1 {
                "Phase"
            } else {
                "Phases"
            };
            let additions = missing
                .iter()
                .map(|criterion| format!("- [ ] {criterion}"))
                .collect::<Vec<_>>()
                .join("\n");
            format!("PLAN.md: {label} {phases}: add under ### Acceptance Criteria:\n{additions}")
        }
    }
}

fn phase_ranges(locations: &[plan::Location]) -> String {
    let mut ranges = Vec::new();
    let mut phases = locations.iter().map(|location| location.phase).peekable();
    while let Some(start) = phases.next() {
        let mut end = start;
        while phases
            .peek()
            .is_some_and(|next| phase_id::consecutive(end, *next))
        {
            if let Some(next) = phases.next() {
                end = next;
            }
        }
        if start == end {
            let range = phase_id::label(start);
            ranges.push(range);
        } else {
            let start = phase_id::label(start);
            let end = phase_id::label(end);
            let range = format!("{start}–{end}");
            ranges.push(range);
        }
    }
    ranges.join(", ")
}

#[tracing::instrument(skip(file))]
pub async fn run(file: &path::Path) -> Result<Checked, Error> {
    let source = match tokio::fs::read_to_string(file).await {
        Ok(source) => source,
        Err(source) => return Err(Error::Read { source }),
    };
    let issues = plan::diagnostics(&source)?;
    let reviewer = if let Ok((reviewer, _)) = plan::metadata(&source) {
        Some(reviewer)
    } else {
        None
    };
    Ok((reviewer, issues))
}
