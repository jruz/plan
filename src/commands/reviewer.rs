use std::{io, path};

use crate::{core::plan, utils::replace_file};

pub type Reviewer = plan::Reviewer;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Change(#[from] plan::Error),
    #[error(" could not read plan: {source}")]
    Read {
        #[from]
        source: io::Error,
    },
    #[error(" could not replace plan: {source}")]
    Write {
        #[from]
        source: replace_file::Error,
    },
}

#[tracing::instrument(skip(file, mode))]
pub async fn run(
    file: &path::Path,
    mode: replace_file::Mode,
    reviewer: plan::Reviewer,
) -> Result<replace_file::Outcome, Error> {
    let target = tokio::fs::canonicalize(file).await?;
    let source = tokio::fs::read_to_string(&target).await?;
    let updated = plan::change_reviewer(&source, reviewer)?;
    if updated == source {
        return Ok(replace_file::Outcome::NoChange);
    }
    let outcome = replace_file::finish(target, source, updated, mode).await?;
    Ok(outcome)
}
