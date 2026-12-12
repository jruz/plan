use std::{iter, num, ops};

use pulldown_cmark::HeadingLevel;

use super::markdown;

pub(in crate::core) const PHASE_PREFIX: &str = "## Phase ";
const USER: &str = "Obtain user approval.";
const REVIEWER: &str = "Obtain reviewer agent approval.";
pub(in crate::core) const COMMIT: &str = "Commit the changes after review approval.";

const BLOCKER_LAST: &str = "`## Blocker` must be the last top-level section";
const CHECKLIST: &str = "expected a checklist with `- [ ]` or `- [x]` items";
pub(in crate::core) const CRITERIA: &str = "### Acceptance Criteria";
pub(in crate::core) const TODOS: &str = "### Todolist";
pub(in crate::core) const PLAN_HEADING: &str = "# PLAN";
pub(in crate::core) const BLOCKER: &str = "## Blocker";
pub(in crate::core) const OPEN: &str = "- [ ] ";
pub(in crate::core) const COMPLETE: &str = "- [x] ";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(" invalid phase source range")]
    EditRange,
    #[error(" invalid phase fragment at line {0}")]
    Fragment(#[source] Box<Self>),
    #[error(" expected exactly one phase in the import file")]
    FragmentCount,
    #[error(" import file must start with `## Phase N: <title>`")]
    FragmentHeading,
    #[error("1: expected front matter with mode: interactive or mode: unattended")]
    InvalidMode,
    #[error(transparent)]
    Markdown(#[from] markdown::Error),
    #[error("1: expected mode front matter; run plan fix --dry-run")]
    MissingMode,
    #[error(" {endpoint} position {position} is out of range (plan has {count} phases)")]
    MovePosition {
        endpoint: &'static str,
        position: usize,
        count: usize,
    },
    #[error(" insertion position {position} is out of range (expected 1 through {last})")]
    Position { last: usize, position: usize },
    #[error(" removal position {position} is out of range (plan has {count} phases)")]
    RemovePosition { position: usize, count: usize },
    #[error("{line}: {message}")]
    Structure { line: usize, message: String },
    #[error(" phase title must be a single non-empty line")]
    Title,
}

pub(in crate::core) struct Violation {
    message: String,
    offset: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Interactive,
    Unattended,
}

pub enum Diagnostic {
    Generic {
        code: &'static str,
        line: usize,
        message: String,
    },
    Missing {
        missing: Vec<&'static str>,
        locations: Vec<Location>,
    },
}

#[derive(serde::Serialize)]
pub struct Location {
    pub line: usize,
    pub phase: usize,
}

#[derive(Clone, Copy)]
enum Expected {
    Criteria,
    CriteriaItems,
    Phase,
    TodoItems,
    Todolist,
}

enum Finding {
    Generic {
        code: &'static str,
        violation: Violation,
    },
    Missing {
        missing: Vec<&'static str>,
        phase: usize,
        offset: usize,
    },
}

pub(in crate::core) struct Sections<'blocks, 'source> {
    pub end: usize,
    pub mode: Mode,
    pub remaining: &'blocks [markdown::Block<'source>],
}

pub(in crate::core) struct Plan {
    pub blocker: usize,
    pub mode: Mode,
    pub phases: Vec<Phase>,
}

pub(in crate::core) struct Phase {
    pub approvals: Vec<usize>,
    pub number: ops::Range<usize>,
    pub removable_todos: Vec<ops::Range<usize>>,
    pub start: usize,
    pub status: Status,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::core) enum Status {
    Complete,
    Open,
}

pub(in crate::core) fn approval(mode: Mode) -> &'static str {
    match mode {
        Mode::Interactive => USER,
        Mode::Unattended => REVIEWER,
    }
}

pub(in crate::core) fn required(mode: Mode) -> [&'static str; 3] {
    [
        "Stage the phase changes for review.",
        approval(mode),
        COMMIT,
    ]
}

pub(in crate::core) fn header(mode: Mode) -> &'static str {
    match mode {
        Mode::Interactive => "---\nmode: interactive\n---",
        Mode::Unattended => "---\nmode: unattended\n---",
    }
}

pub fn metadata(source: &str) -> Result<(Mode, usize), Error> {
    let mut rest = source;
    let mut line = || {
        let end = rest.find(['\n', '\r'])?;
        let (value, tail) = rest.split_at(end);
        rest = tail.strip_prefix("\r\n").or_else(|| tail.get(1..))?;
        Some(value)
    };
    if line() != Some("---") {
        return Err(Error::MissingMode);
    }
    let mode = match line() {
        Some("mode: interactive") => Mode::Interactive,
        Some("mode: unattended") => Mode::Unattended,
        _ => return Err(Error::InvalidMode),
    };
    if line() != Some("---") {
        return Err(Error::InvalidMode);
    }
    Ok((mode, source.len() - rest.len()))
}

pub fn change_mode(source: &str, mode: Mode) -> Result<String, Error> {
    let plan = parse(source)?;
    if plan.mode == mode {
        let unchanged = source.to_owned();
        return Ok(unchanged);
    }
    let mut updated = source.to_owned();
    for phase in plan
        .phases
        .iter()
        .rev()
        .filter(|phase| phase.status == Status::Open)
    {
        for start in &phase.approvals {
            let end = start + OPEN.len() + approval(plan.mode).len();
            updated.replace_range(*start..end, &format!("{OPEN}{}", approval(mode)));
        }
    }
    let (_, end) = metadata(source)?;
    let prefix = source.get(..end).ok_or(Error::EditRange)?;
    let new_header = match mode {
        Mode::Interactive => prefix.replace("unattended", "interactive"),
        Mode::Unattended => prefix.replace("interactive", "unattended"),
    };
    updated.replace_range(..end, &new_header);
    check(&updated)?;
    Ok(updated)
}
pub(in crate::core) fn phase_heading_text(number: usize, title: &str) -> String {
    format!("{PHASE_PREFIX}{number}: {title}")
}

pub(in crate::core) fn render_phase(
    number: usize,
    title: &str,
    todos: &[String],
    criteria: &[String],
    newline: &str,
) -> String {
    let heading = phase_heading_text(number, title);
    let todos = todos.join(newline);
    let criteria = criteria.join(newline);
    [
        heading.as_str(),
        "",
        TODOS,
        "",
        &todos,
        "",
        CRITERIA,
        "",
        &criteria,
        "",
        "",
    ]
    .join(newline)
}

pub fn example(mode: Mode) -> String {
    let phases = [
        (
            "Explain validation",
            COMPLETE,
            [
                "Document the `plan check` command.",
                "Explain where diagnostics appear.",
            ],
            vec!["`plan check` accepts a valid plan."],
        ),
        (
            "Add troubleshooting guidance",
            OPEN,
            [
                "Show a diagnostic for an out-of-order phase.",
                "Show the corrected phase heading.",
            ],
            vec![
                "`plan check` rejects the broken example at the expected line.",
                "`plan check` accepts the corrected example.",
            ],
        ),
    ];
    let mut output = format!("{}\n\n{PLAN_HEADING}\n\n", header(mode));
    for (index, (title, marker, todos, criteria)) in phases.into_iter().enumerate() {
        let todos: Vec<String> = todos
            .into_iter()
            .map(|item| format!("{marker}{item}"))
            .collect();
        let requirements = required(mode);
        let criteria: Vec<String> = criteria
            .into_iter()
            .chain([
                "`just check` passes.",
                "`just test` passes.",
                "`slop-detector` passes.",
            ])
            .chain(requirements)
            .map(|item| format!("{marker}{item}"))
            .collect();
        let phase = render_phase(index + 1, title, &todos, &criteria, "\n");
        output.push_str(&phase);
    }
    output.push_str(BLOCKER);
    output.push('\n');
    output
}

pub fn check(source: &str) -> Result<(), Error> {
    parse(source)?;
    Ok(())
}

pub fn diagnostics(source: &str) -> Result<Vec<Diagnostic>, Error> {
    let (mode, start) = match metadata(source) {
        Ok(info) => info,
        Err(error) => {
            return Ok(vec![Diagnostic::Generic {
                code: if matches!(error, Error::MissingMode) {
                    "missing_mode"
                } else {
                    "invalid_mode"
                },
                line: 1,
                message: error.to_string().trim_start_matches("1: ").to_owned(),
            }]);
        }
    };
    let blocks = markdown::blocks(source, start)?;
    let end = source.len();
    let mut sections = Sections {
        remaining: &blocks,
        mode,
        end,
    };
    let Err(first) = validate(&mut sections) else {
        let findings = Vec::new();
        return Ok(findings);
    };
    let mut findings = recover(&blocks, end, mode);
    if findings.is_empty() {
        findings.push(Finding::Generic {
            code: "invalid_structure",
            violation: first,
        });
    }
    let newlines: Vec<_> = source
        .bytes()
        .enumerate()
        .filter_map(|(offset, byte)| (byte == b'\n').then_some(offset))
        .collect();
    let mut diagnostics = Vec::new();
    for finding in findings {
        match finding {
            Finding::Generic { code, violation } => {
                let line = newlines.partition_point(|offset| *offset < violation.offset) + 1;
                diagnostics.push(Diagnostic::Generic {
                    code,
                    line,
                    message: violation.message,
                });
            }
            Finding::Missing {
                missing,
                phase,
                offset,
            } => {
                let line = newlines.partition_point(|newline| *newline < offset) + 1;
                let location = Location { line, phase };
                let group = diagnostics.iter_mut().find(|diagnostic| matches!(diagnostic, Diagnostic::Missing { missing: existing, .. } if *existing == missing));
                if let Some(Diagnostic::Missing { locations, .. }) = group {
                    locations.push(location);
                } else {
                    diagnostics.push(Diagnostic::Missing {
                        missing,
                        locations: vec![location],
                    });
                }
            }
        }
    }
    Ok(diagnostics)
}

fn read_phase_number(text: &str) -> Option<usize> {
    let (digits, _) = text.strip_prefix(PHASE_PREFIX)?.split_once(':')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let initial: usize = 0;
    digits.bytes().try_fold(initial, |number, byte| {
        let digit = usize::from(byte - b'0');
        number.checked_mul(10)?.checked_add(digit)
    })
}

pub(in crate::core) fn archived(block: &markdown::Block<'_>) -> bool {
    let Some((opening, _)) = block.text.split_once('\n') else {
        return false;
    };
    let Some(fence) = opening.trim_end().strip_suffix("plan-archive") else {
        return false;
    };
    fence.starts_with("~~~")
        && fence.bytes().all(|byte| byte == b'~')
        && block.text.trim_end().ends_with(fence)
}

fn recover(blocks: &[markdown::Block<'_>], end: usize, mode: Mode) -> Vec<Finding> {
    let mut findings = Vec::new();
    let body = match blocks.split_first() {
        Some((block, rest)) if heading(block, HeadingLevel::H1, PLAN_HEADING) => rest,
        Some((block, rest)) if matches!(block.kind, markdown::Kind::Heading(HeadingLevel::H1)) => {
            finding(
                &mut findings,
                block.offset,
                "invalid_plan_heading",
                &format!("expected `{PLAN_HEADING}`"),
            );
            rest
        }
        first => {
            let offset = match first {
                Some((block, _)) => block.offset,
                None => end,
            };
            finding(
                &mut findings,
                offset,
                "invalid_plan_heading",
                &format!("expected `{PLAN_HEADING}`"),
            );
            blocks
        }
    };
    let mut ordinal = 0;
    let mut phase_number = None;
    let mut criteria_offset = 0;
    let mut expected = Expected::Phase;
    let mut todos_done = false;
    let has_archive = body.first().is_some_and(archived);
    let skip = usize::from(has_archive);
    let mut remaining = body.iter().skip(skip);
    while let Some(block) = remaining.next() {
        if heading(block, HeadingLevel::H2, BLOCKER) {
            finish_phase(expected, block.offset, &mut findings);
            for extra in remaining.filter(|extra| top_level_heading(extra)) {
                finding(
                    &mut findings,
                    extra.offset,
                    "section_after_blocker",
                    BLOCKER_LAST,
                );
            }
            return findings;
        }
        let bare_phase = PHASE_PREFIX.trim_end();
        if matches!(block.kind, markdown::Kind::Heading(HeadingLevel::H2))
            && (block.text.starts_with(PHASE_PREFIX)
                || heading(block, HeadingLevel::H2, bare_phase))
        {
            finish_phase(expected, block.offset, &mut findings);
            ordinal += 1;
            todos_done = false;
            phase_number = read_phase_number(block.text);
            if !phase_heading(block, ordinal) {
                let message = expected_phase(ordinal);
                finding(
                    &mut findings,
                    block.offset,
                    "invalid_phase_heading",
                    &message,
                );
            }
            expected = Expected::Todolist;
            continue;
        }
        if heading(block, HeadingLevel::H3, CRITERIA) {
            criteria_offset = block.offset;
        }
        if matches!(expected, Expected::TodoItems)
            && let markdown::Kind::List(items) = &block.kind
        {
            todos_done = items.iter().all(|item| item.checked == Some(true));
        }
        let policy = (mode, todos_done);
        expected = recover_block(
            policy,
            expected,
            ordinal,
            phase_number,
            criteria_offset,
            block,
            &mut findings,
        );
    }
    finish_phase(expected, end, &mut findings);
    finding(
        &mut findings,
        end,
        "missing_blocker",
        &format!("expected `{BLOCKER}`"),
    );
    findings
}

fn top_level_heading(block: &markdown::Block<'_>) -> bool {
    matches!(
        block.kind,
        markdown::Kind::Heading(HeadingLevel::H1 | HeadingLevel::H2)
    )
}

fn recover_block(
    (mode, todos_done): (Mode, bool),
    expected: Expected,
    ordinal: usize,
    phase_number: Option<usize>,
    criteria_offset: usize,
    block: &markdown::Block<'_>,
    findings: &mut Vec<Finding>,
) -> Expected {
    let offset = block.offset;
    match expected {
        Expected::Todolist if heading(block, HeadingLevel::H3, TODOS) => Expected::TodoItems,
        Expected::Todolist | Expected::TodoItems | Expected::Criteria
            if heading(block, HeadingLevel::H3, CRITERIA) =>
        {
            missing_todos(expected, offset, findings);
            Expected::CriteriaItems
        }
        Expected::TodoItems | Expected::CriteriaItems => {
            if let markdown::Kind::List(items) = &block.kind {
                if items.is_empty() {
                    finding(findings, offset, "invalid_checklist", CHECKLIST);
                }
                for item in items.iter().filter(|item| !valid_item(item)) {
                    finding(findings, item.offset, "invalid_checklist_item", CHECKLIST);
                }
                if matches!(expected, Expected::CriteriaItems)
                    && !(todos_done && items.iter().all(|item| item.checked == Some(true)))
                {
                    let missing: Vec<_> = missing_criteria(items, mode).collect();
                    if !missing.is_empty() {
                        if let Some(phase) = phase_number {
                            findings.push(Finding::Missing {
                                missing,
                                phase,
                                offset: criteria_offset,
                            });
                        } else {
                            for criterion in missing {
                                let message =
                                    format!("missing required acceptance criterion `{criterion}`");
                                finding(
                                    findings,
                                    block.offset + block.text.len(),
                                    "missing_required_criterion",
                                    &message,
                                );
                            }
                        }
                    }
                }
                return match expected {
                    Expected::TodoItems => Expected::Criteria,
                    Expected::CriteriaItems => Expected::Phase,
                    Expected::Phase | Expected::Todolist | Expected::Criteria => expected,
                };
            }
            unexpected(expected, ordinal, offset, findings)
        }
        Expected::Phase | Expected::Todolist | Expected::Criteria => {
            unexpected(expected, ordinal, offset, findings)
        }
    }
}

fn unexpected(
    expected: Expected,
    ordinal: usize,
    offset: usize,
    findings: &mut Vec<Finding>,
) -> Expected {
    let message = match expected {
        Expected::Phase => expected_phase(ordinal + 1),
        Expected::Todolist => format!("expected `{TODOS}`"),
        Expected::Criteria => format!("expected `{CRITERIA}`"),
        Expected::TodoItems | Expected::CriteriaItems => CHECKLIST.to_string(),
    };
    finding(findings, offset, "unexpected_block", &message);
    expected
}

fn missing_todos(expected: Expected, offset: usize, findings: &mut Vec<Finding>) {
    match expected {
        Expected::Todolist => finding(
            findings,
            offset,
            "missing_todolist",
            &format!("expected `{TODOS}`"),
        ),
        Expected::TodoItems => finding(findings, offset, "missing_checklist", CHECKLIST),
        Expected::Phase | Expected::Criteria | Expected::CriteriaItems => (),
    }
}

fn finish_phase(expected: Expected, offset: usize, findings: &mut Vec<Finding>) {
    missing_todos(expected, offset, findings);
    match expected {
        Expected::Todolist | Expected::TodoItems | Expected::Criteria => {
            finding(
                findings,
                offset,
                "missing_acceptance_criteria",
                &format!("expected `{CRITERIA}`"),
            );
        }
        Expected::CriteriaItems => finding(findings, offset, "missing_checklist", CHECKLIST),
        Expected::Phase => (),
    }
}

fn finding(findings: &mut Vec<Finding>, offset: usize, code: &'static str, message: &str) {
    let violation = Violation {
        offset,
        message: message.to_string(),
    };
    findings.push(Finding::Generic { code, violation });
}

fn expected_phase(number: usize) -> String {
    format!("expected `{PHASE_PREFIX}{number}: <title>` or `{BLOCKER}`")
}

pub fn move_phase(
    source: &str,
    from: num::NonZeroUsize,
    to: num::NonZeroUsize,
) -> Result<Option<String>, Error> {
    let plan = parse(source)?;
    let count = plan.phases.len();
    let from = move_index(from, count, "source")?;
    let to = move_index(to, count, "destination")?;
    if from == to {
        return Ok(None);
    }

    let ends = plan.phases.iter().skip(1).map(|phase| phase.start);
    let blocker = iter::once(plan.blocker);
    let ends = ends.chain(blocker);
    let mut spans: Vec<_> = plan.phases.iter().zip(ends).collect();
    let first = from.min(to);
    let last = from.max(to);
    let affected = spans.get_mut(first..=last).ok_or(Error::EditRange)?;
    let (initial, _) = affected.first().ok_or(Error::EditRange)?;
    let (_, final_end) = affected.last().ok_or(Error::EditRange)?;
    let prefix_end = line_start(source, initial.start)?;
    let suffix_start = line_start(source, *final_end)?;
    if from < to {
        affected.rotate_left(1);
    } else {
        affected.rotate_right(1);
    }

    let length = source.len();
    let mut updated = String::with_capacity(length);
    append(&mut updated, source, 0..prefix_end)?;
    for (index, (phase, end)) in affected.iter().enumerate() {
        let start = line_start(source, phase.start)?;
        let end = line_start(source, *end)?;
        append(&mut updated, source, start..phase.number.start)?;
        let digits = (first + index + 1).to_string();
        updated.push_str(&digits);
        append(&mut updated, source, phase.number.end..end)?;
    }
    append(&mut updated, source, suffix_start..length)?;
    check(&updated)?;
    let replacement = Some(updated);
    Ok(replacement)
}

fn move_index(
    position: num::NonZeroUsize,
    count: usize,
    endpoint: &'static str,
) -> Result<usize, Error> {
    let position = position.get();
    if position > count {
        return Err(Error::MovePosition {
            endpoint,
            position,
            count,
        });
    }
    Ok(position - 1)
}

pub fn prune(source: &str, todos: bool) -> Result<Option<String>, Error> {
    let plan = parse(source)?;
    if !plan.phases.iter().any(|phase| {
        phase.status == Status::Complete || (todos && !phase.removable_todos.is_empty())
    }) {
        return Ok(None);
    }
    let updated = retain(source, &plan, todos, |_, phase| {
        phase.status == Status::Open
    })?;
    let replacement = Some(updated);
    Ok(replacement)
}

pub fn remove(source: &str, position: num::NonZeroUsize) -> Result<String, Error> {
    let plan = parse(source)?;
    let count = plan.phases.len();
    let position = position.get();
    if position > count {
        return Err(Error::RemovePosition { position, count });
    }
    retain(source, &plan, false, |index, _| index + 1 != position)
}

fn retain(
    source: &str,
    plan: &Plan,
    prune_todos: bool,
    keep: impl Fn(usize, &Phase) -> bool,
) -> Result<String, Error> {
    let length = source.len();
    let mut updated = String::with_capacity(length);
    let mut cursor = 0;
    let mut number: usize = 1;
    let mut phases = plan.phases.iter().enumerate().peekable();
    let boundary = if prune_todos {
        heading_start
    } else {
        line_start
    };
    while let Some((index, phase)) = phases.next() {
        let start = boundary(source, phase.start)?;
        append(&mut updated, source, cursor..start)?;
        let next_heading = match phases.peek() {
            Some((_, next)) => next.start,
            None => plan.blocker,
        };
        let end = boundary(source, next_heading)?;
        if keep(index, phase) {
            append(&mut updated, source, start..phase.number.start)?;
            let digits = number.to_string();
            updated.push_str(&digits);
            let todos = if prune_todos {
                phase.removable_todos.as_slice()
            } else {
                &[]
            };
            append_without_todos(&mut updated, source, phase.number.end..end, todos)?;
            number += 1;
        }
        cursor = end;
    }
    append(&mut updated, source, cursor..length)?;
    check(&updated)?;
    Ok(updated)
}

fn append_without_todos(
    output: &mut String,
    source: &str,
    range: ops::Range<usize>,
    todos: &[ops::Range<usize>],
) -> Result<(), Error> {
    let mut cursor = range.start;
    for todo in todos {
        append(output, source, cursor..todo.start)?;
        cursor = todo.end;
    }
    append(output, source, cursor..range.end)
}

fn heading_start(source: &str, offset: usize) -> Result<usize, Error> {
    let prefix = source.get(..offset).ok_or(Error::EditRange)?;
    let before_indent = prefix.trim_end_matches([' ', '\t']);
    let start = before_indent.len();
    Ok(start)
}

pub(in crate::core) fn line_start(source: &str, offset: usize) -> Result<usize, Error> {
    let prefix = source.get(..offset).ok_or(Error::EditRange)?;
    match prefix.rfind('\n') {
        Some(newline) => Ok(newline + 1),
        None => Ok(0),
    }
}

pub(in crate::core) fn append(
    output: &mut String,
    source: &str,
    range: ops::Range<usize>,
) -> Result<(), Error> {
    let text = source.get(range).ok_or(Error::EditRange)?;
    output.push_str(text);
    Ok(())
}

pub(in crate::core) fn parse(source: &str) -> Result<Plan, Error> {
    let (mode, start) = metadata(source)?;
    let blocks = markdown::blocks(source, start)?;
    let mut sections = Sections {
        mode,
        remaining: &blocks,
        end: source.len(),
    };
    match validate(&mut sections) {
        Ok(plan) => Ok(plan),
        Err(issue) => {
            let diagnostic = at_line(source, issue);
            Err(diagnostic)
        }
    }
}

pub(in crate::core) fn at_line(source: &str, issue: Violation) -> Error {
    let line = source
        .bytes()
        .take(issue.offset)
        .filter(|byte| *byte == b'\n')
        .count()
        + 1;
    Error::Structure {
        line,
        message: issue.message,
    }
}

fn invalid<T>(offset: usize, message: &str) -> Result<T, Violation> {
    let message = message.to_string();
    Err(Violation { message, offset })
}

fn take<'blocks, 'source>(
    sections: &mut Sections<'blocks, 'source>,
    message: &str,
    accepts: impl FnOnce(&markdown::Block<'_>) -> bool,
) -> Result<&'blocks markdown::Block<'source>, Violation> {
    let Some((block, rest)) = sections.remaining.split_first() else {
        return invalid(sections.end, message);
    };
    if !accepts(block) {
        return invalid(block.offset, message);
    }
    sections.remaining = rest;
    Ok(block)
}

fn heading(block: &markdown::Block<'_>, level: HeadingLevel, text: &str) -> bool {
    matches!(block.kind, markdown::Kind::Heading(actual) if actual == level)
        && block.text.trim_end_matches(['\r', '\n']) == text
}

fn section(
    sections: &mut Sections<'_, '_>,
    level: HeadingLevel,
    text: &str,
) -> Result<(), Violation> {
    let message = format!("expected `{text}`");
    take(sections, &message, |block| heading(block, level, text))?;
    Ok(())
}

fn todo_span(item: &markdown::Item<'_>) -> ops::Range<usize> {
    let text = item.text;
    let content = text.trim_end_matches([' ', '\t', '\r', '\n']);
    let content_length = content.len();
    let (_, trailing) = text.split_at(content_length);
    let ending = trailing.trim_start_matches([' ', '\t']);
    let width = match ending.as_bytes() {
        [b'\r', b'\n', ..] => 2,
        [] => 0,
        [_, ..] => 1,
    };
    let length = text.len() - ending.len() + width;
    item.offset..item.offset + length
}

fn valid_item(item: &markdown::Item<'_>) -> bool {
    let prefix = match item.checked {
        Some(true) => COMPLETE,
        Some(false) => OPEN,
        None => return false,
    };
    item.text
        .trim_end()
        .strip_prefix(prefix)
        .is_some_and(|text| !text.trim().is_empty() && !text.contains('\n'))
}

fn missing_criteria<'items>(
    items: &'items [markdown::Item<'_>],
    mode: Mode,
) -> impl Iterator<Item = &'static str> + 'items {
    required(mode).into_iter().filter(|criterion| {
        !items.iter().any(|item| {
            valid_item(item)
                && item.text.trim_end_matches(['\r', '\n']).get(OPEN.len()..) == Some(*criterion)
        })
    })
}

fn checklist<'blocks, 'source>(
    sections: &mut Sections<'blocks, 'source>,
    name: &str,
) -> Result<(Status, &'blocks [markdown::Item<'source>]), Violation> {
    section(sections, HeadingLevel::H3, name)?;
    let message = CHECKLIST;
    let block = take(sections, message, |block| {
        matches!(block.kind, markdown::Kind::List(_))
    })?;
    let markdown::Kind::List(items) = &block.kind else {
        return invalid(block.offset, message);
    };
    let mut status = Status::Complete;
    if items.is_empty() {
        return invalid(block.offset, message);
    }
    for item in items {
        if !valid_item(item) {
            return invalid(item.offset, message);
        }
        if item.checked == Some(false) {
            status = Status::Open;
        }
    }
    Ok((status, items))
}

fn validate(sections: &mut Sections<'_, '_>) -> Result<Plan, Violation> {
    let expected = format!("expected `{PLAN_HEADING}`");
    take(sections, &expected, |block| {
        heading(block, HeadingLevel::H1, PLAN_HEADING)
    })?;

    if let Some((first, rest)) = sections.remaining.split_first()
        && archived(first)
    {
        sections.remaining = rest;
    }
    let mut phases = Vec::new();
    while let Some(block) = sections.remaining.first() {
        if heading(block, HeadingLevel::H2, BLOCKER) {
            break;
        }
        let number = phases.len() + 1;
        let phase = phase(sections, number)?;
        phases.push(phase);
    }
    let expected_blocker = format!("expected `{BLOCKER}`");
    let blocker = take(sections, &expected_blocker, |block| {
        heading(block, HeadingLevel::H2, BLOCKER)
    })?;
    if let Some(block) = sections
        .remaining
        .iter()
        .find(|block| top_level_heading(block))
    {
        return invalid(block.offset, BLOCKER_LAST);
    }
    Ok(Plan {
        mode: sections.mode,
        blocker: blocker.offset,
        phases,
    })
}

fn phase_heading(block: &markdown::Block<'_>, number: usize) -> bool {
    let prefix = phase_heading_text(number, "");
    matches!(block.kind, markdown::Kind::Heading(HeadingLevel::H2))
        && block
            .text
            .trim_end_matches(['\r', '\n'])
            .strip_prefix(&prefix)
            .is_some_and(|title| !title.trim().is_empty())
}

pub(in crate::core) fn phase(
    sections: &mut Sections<'_, '_>,
    number: usize,
) -> Result<Phase, Violation> {
    let digits = number.to_string();
    let message = expected_phase(number);
    let heading = take(sections, &message, |block| phase_heading(block, number))?;
    let (todo_status, todos) = checklist(sections, TODOS)?;
    let (criteria_status, criteria) = checklist(sections, CRITERIA)?;
    let status = match (todo_status, criteria_status) {
        (Status::Complete, Status::Complete) => Status::Complete,
        (Status::Open, _) | (_, Status::Open) => Status::Open,
    };
    let mut approvals = Vec::new();
    if status == Status::Open {
        if let Some(criterion) = missing_criteria(criteria, sections.mode).next() {
            let missing = format!("missing required acceptance criterion `{criterion}`");
            let last = criteria.last().ok_or_else(|| Violation {
                offset: heading.offset,
                message: CHECKLIST.to_owned(),
            })?;
            return invalid(last.offset + last.text.len(), &missing);
        }
        let expected_approval = approval(sections.mode);
        for item in criteria.iter().rev() {
            if item.text.trim_end_matches(['\r', '\n']).get(OPEN.len()..) == Some(expected_approval)
            {
                approvals.push(item.offset);
            }
        }
    }
    let start = heading.offset;
    let digits_start = start + PHASE_PREFIX.len();
    let digits_end = digits_start + digits.len();
    let removable_todos = todos
        .iter()
        .enumerate()
        .filter(|(index, item)| {
            item.checked == Some(true) && (todo_status == Status::Open || index + 1 < todos.len())
        })
        .map(|(_, item)| todo_span(item))
        .collect();
    Ok(Phase {
        approvals,
        number: digits_start..digits_end,
        removable_todos,
        start,
        status,
    })
}
