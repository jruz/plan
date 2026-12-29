use crate::utils::phase_id::{self, PhaseId};

use super::markdown;
use super::plan::{
    Error, PHASE_PREFIX, Sections, Violation, append, at_line, check, line_start, parse, phase,
};

#[derive(Clone, Copy)]
pub enum Input<'source> {
    Fragment(&'source str),
    Title(&'source str),
}

pub fn insert(source: &str, position: PhaseId, input: Input<'_>) -> Result<String, Error> {
    let plan = parse(source)?;
    let last = plan.phases.last().map_or(1, |phase| phase.id.major + 1);
    let group = plan
        .phases
        .partition_point(|phase| phase.id.major < position.major);
    let siblings = plan
        .phases
        .iter()
        .skip(group)
        .take_while(|phase| phase.id.major == position.major)
        .count();
    if position.major > last || position.minor.is_some_and(|minor| minor > siblings + 1) {
        return Err(Error::Position {
            position: phase_id::label(position),
            last,
        });
    }
    let index = group + position.minor.map_or(0, |minor| minor - 1);
    let offset = plan
        .phases
        .get(index)
        .map_or(plan.blocker, |phase| phase.start);
    let start = line_start(source, offset)?;
    let newline = if source
        .split_once('\n')
        .is_some_and(|(line, _)| line.ends_with('\r'))
    {
        "\r\n"
    } else {
        "\n"
    };
    let new_phase = match input {
        Input::Fragment(fragment) => import(fragment, position, newline)?,
        Input::Title(title) => starter(title, position, newline)?,
    };
    let mut updated = String::new();
    let promote = position.minor == Some(2)
        && plan
            .phases
            .get(group)
            .is_some_and(|phase| phase.id.minor.is_none());
    let mut prefix = 0;
    if promote {
        let first = plan.phases.get(group).ok_or(Error::EditRange)?;
        prefix = first.number.end;
        append(&mut updated, source, 0..prefix)?;
        updated.push_str(".1");
    }
    append(&mut updated, source, prefix..start)?;
    updated.push_str(&new_phase);
    let mut cursor = start;
    for following in plan.phases.iter().skip(index) {
        let mut number = following.id;
        if position.minor.is_none() || siblings == 0 {
            number.major += 1;
        } else if number.major == position.major {
            let next = number.minor.map_or(2, |minor| minor + 1);
            number.minor = Some(next);
        } else {
            break;
        }
        append(&mut updated, source, cursor..following.number.start)?;
        let digits = phase_id::label(number);
        updated.push_str(&digits);
        cursor = following.number.end;
    }
    let end = source.len();
    append(&mut updated, source, cursor..end)?;
    check(&updated)?;
    Ok(updated)
}

fn starter(title: &str, position: PhaseId, newline: &str) -> Result<String, Error> {
    let title = title.trim();
    if title.is_empty() || title.contains(['\r', '\n']) {
        return Err(Error::Title);
    }
    let marker = super::plan::OPEN;
    let todos = [format!("{marker}Define the implementation steps.")];
    let requirements = super::plan::REQUIRED;
    let criteria: Vec<String> = std::iter::once("Define how to verify the outcome.")
        .chain(requirements)
        .map(|item| format!("{marker}{item}"))
        .collect();
    let text = super::plan::render_phase(position, title, &todos, &criteria, newline);
    Ok(text)
}

fn import(source: &str, position: PhaseId, newline: &str) -> Result<String, Error> {
    let blocks = markdown::blocks(source, 0)?;
    let block = blocks.first().ok_or(Error::FragmentHeading)?;
    let number = block
        .text
        .strip_prefix(PHASE_PREFIX)
        .and_then(|text| text.split_once(':'))
        .map(|(digits, _)| digits)
        .ok_or(Error::FragmentHeading)?;
    let Some(number) = phase_id::read(number) else {
        return Err(Error::FragmentHeading);
    };
    let end = source.len();
    let mut sections = Sections {
        end,
        remaining: &blocks,
    };

    let phase = match phase(&mut sections, number) {
        Ok(phase) => phase,
        Err(issue) => return fragment_error(source, issue),
    };
    if !sections.remaining.is_empty() {
        return Err(Error::FragmentCount);
    }
    let mut updated = String::new();
    append(&mut updated, source, 0..phase.number.start)?;
    let digits = phase_id::label(position);
    updated.push_str(&digits);
    append(&mut updated, source, phase.number.end..end)?;
    separate(&mut updated, newline);
    Ok(updated)
}

fn fragment_error<T>(source: &str, issue: Violation) -> Result<T, Error> {
    let diagnostic = at_line(source, issue);
    let error = Box::new(diagnostic);
    let fragment = Error::Fragment(error);
    Err(fragment)
}

fn separate(text: &mut String, newline: &str) {
    if !text.ends_with('\n') {
        text.push_str(newline);
    }
    let without_newline = text.trim_end_matches('\n');
    let without_cr = without_newline.strip_suffix('\r');
    if !text.ends_with("\n\n") && !without_cr.is_some_and(|line| line.ends_with('\n')) {
        text.push_str(newline);
    }
}
