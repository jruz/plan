use crate::utils::phase_id;
use pulldown_cmark::HeadingLevel;

use super::{markdown, plan};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Markdown(#[from] markdown::Error),
    #[error(transparent)]
    Plan(#[from] plan::Error),
}

struct Phase {
    criteria: Vec<String>,
    id: Option<phase_id::PhaseId>,
    title: String,
    todos: Vec<String>,
}

#[derive(Clone, Copy)]
enum Section {
    Blocker,
    Criteria,
    Other,
    Todos,
}

fn legacy_header(source: &str) -> bool {
    let mut lines = source.lines();
    if lines.next() != Some("---") {
        return false;
    }
    let mut found = false;
    for line in lines {
        if line == "---" {
            return found;
        }
        let Some(("iteration" | "max_iterations", value)) = line.split_once(": ") else {
            return false;
        };
        if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
        found = true;
    }
    false
}

fn archive(source: &str, blocks: &[markdown::Block<'_>], keep_context: bool) -> String {
    if let Some(block) = blocks.iter().find(|block| plan::archived(block)) {
        return block.text.trim_end().to_owned();
    }
    if !keep_context {
        return String::new();
    }
    let mut fence = String::from("~~~");
    while source.contains(&fence) {
        fence.push('~');
    }
    let newline = if source.ends_with('\n') { "" } else { "\n" };
    format!("{fence}plan-archive\n{source}{newline}{fence}")
}

fn migrate_reviewer(source: &str) -> String {
    let header: Vec<_> = source.lines().take(3).collect();
    let (old, new) = match header.as_slice() {
        ["---", "mode: interactive", "---"] => ("mode: interactive", "reviewer: human"),
        ["---", "mode: unattended", "---"] => ("mode: unattended", "reviewer: agent"),
        _ => return source.to_owned(),
    };
    source.replacen(old, new, 1)
}

pub fn rebuild(source: &str, keep_context: bool) -> Result<String, Error> {
    let migrated = migrate_reviewer(source);
    let legacy = legacy_header(&migrated);
    let (reviewer, start) = if legacy || !migrated.starts_with("---") {
        (plan::Reviewer::Human, 0)
    } else {
        plan::metadata(&migrated)?
    };
    let blocks = markdown::blocks(&migrated, start)?;
    let mut phases: Vec<Phase> = Vec::new();
    let mut section = Section::Other;
    let mut acceptance_level = None;
    let mut blocker = String::new();
    let mut title = "PLAN";
    for block in &blocks {
        if let markdown::Kind::Heading(level) = block.kind {
            let text = block.text.trim();
            if level == HeadingLevel::H1 {
                title = match text.strip_prefix("# Plan: ") {
                    Some(value) => value,
                    None => match text.strip_prefix("# ") {
                        Some(name) if keep_context => name,
                        _ => "PLAN",
                    },
                };
                section = Section::Other;
                acceptance_level = None;
            } else if level == HeadingLevel::H2 {
                acceptance_level = None;
                let heading = match text.strip_prefix("## ") {
                    Some(value) => value,
                    None => text,
                };
                if text == plan::BLOCKER {
                    section = Section::Blocker;
                } else if acceptance_heading(heading)
                    && matches!(section, Section::Todos | Section::Criteria)
                {
                    section = Section::Criteria;
                    acceptance_level = Some(2);
                } else {
                    let phase_title = if heading == "Steps" {
                        title
                    } else {
                        phase_title(heading)
                    };
                    let id = heading_id(heading);
                    phases.push(Phase {
                        id,
                        criteria: Vec::new(),
                        title: phase_title.to_string(),
                        todos: Vec::new(),
                    });
                    section = Section::Todos;
                }
            } else if matches!(section, Section::Blocker | Section::Other) {
                section = Section::Other;
            } else {
                let depth = heading_depth(level);
                if acceptance_level.is_some_and(|acceptance| depth > acceptance) {
                    continue;
                }
                let heading = text.trim_start_matches('#').trim_start();
                if acceptance_heading(heading) {
                    section = Section::Criteria;
                    acceptance_level = Some(depth);
                } else {
                    section = Section::Todos;
                    acceptance_level = None;
                }
            }
            continue;
        }
        if matches!(section, Section::Blocker) {
            let text = block.text.trim_end();
            blocker.push_str(text);
            blocker.push_str("\n\n");
            continue;
        }
        if let Some(phase) = phases.last_mut()
            && let markdown::Kind::List(items) = &block.kind
        {
            if keep_context
                && matches!(section, Section::Criteria)
                && items.iter().all(|item| item.checked.is_none())
            {
                for item in items {
                    if let Some(body) = item.text.strip_prefix("- ") {
                        let trimmed = body.trim();
                        let criterion = flatten(trimmed);
                        phase.criteria.push(format!("{}{criterion}", plan::OPEN));
                    }
                }
            } else {
                collect_items(phase, section, items)?;
            }
        }
    }
    let context = archive(source, &blocks, keep_context);
    render(&phases, &blocker, reviewer, &context)
}

fn acceptance_heading(heading: &str) -> bool {
    let canonical = plan::CRITERIA.trim_start_matches('#').trim_start();
    heading == canonical || heading.starts_with("Accept")
}

fn collect_items(
    phase: &mut Phase,
    section: Section,
    items: &[markdown::Item<'_>],
) -> Result<(), Error> {
    let mut end = 0;
    for item in items {
        if item.offset < end {
            continue;
        }
        end = item.offset + item.text.len();
        let text = item.text.trim_end();
        let valid_parent = (text.starts_with(plan::OPEN) || text.starts_with(plan::COMPLETE))
            && text
                .get(plan::OPEN.len()..)
                .is_some_and(|body| !body.trim().is_empty());
        for (index, task) in markdown::tasks(item.text)?.into_iter().enumerate() {
            if index == 0 && item.checked.is_some() && !valid_parent {
                continue;
            }
            let trimmed = task.text.trim();
            let body = flatten(trimmed);
            if body.is_empty() {
                continue;
            }
            let marker = if task.checked {
                plan::COMPLETE
            } else {
                plan::OPEN
            };
            let formatted = format!("{marker}{body}");
            match section {
                Section::Todos => phase.todos.push(formatted),
                Section::Criteria => phase.criteria.push(formatted),
                Section::Other | Section::Blocker => (),
            }
        }
    }
    Ok(())
}

fn flatten(body: &str) -> String {
    let mut lines = body.lines();
    let Some(first) = lines.next() else {
        return String::new();
    };
    let mut result = first.to_string();
    for line in lines {
        result.push(' ');
        let continuation = line.trim_start();
        result.push_str(continuation);
    }
    result
}

fn heading_depth(level: HeadingLevel) -> usize {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn render(
    phases: &[Phase],
    blocker: &str,
    reviewer: plan::Reviewer,
    context: &str,
) -> Result<String, Error> {
    let mut output = format!("{}\n\n{}\n\n", plan::header(reviewer), plan::PLAN_HEADING);
    if !context.is_empty() {
        output.push_str(context);
        output.push_str("\n\n");
    }
    let mut sequence = phase_id::Sequence::default();
    for phase in phases {
        if phase.todos.is_empty() || phase.criteria.is_empty() {
            continue;
        }
        let number = phase_id::advance(&mut sequence, phase.id);
        let mut criteria = phase.criteria.clone();
        let complete = phase
            .todos
            .iter()
            .chain(&phase.criteria)
            .all(|item| item.starts_with(plan::COMPLETE));
        if !complete {
            for required in plan::REQUIRED {
                if criteria
                    .iter()
                    .any(|item| item.get(plan::OPEN.len()..) == Some(required))
                {
                    continue;
                }
                let added = format!("{}{required}", plan::OPEN);
                let before_commit = criteria
                    .iter()
                    .position(|item| item.get(plan::OPEN.len()..) == Some(plan::COMMIT));
                if let Some(index) = before_commit {
                    criteria.insert(index, added);
                } else {
                    criteria.push(added);
                }
            }
        }
        let rendered = plan::render_phase(number, &phase.title, &phase.todos, &criteria, "\n");
        output.push_str(&rendered);
    }
    output.push_str(plan::BLOCKER);
    output.push('\n');
    if !blocker.is_empty() {
        output.push('\n');
        let text = blocker.trim_end();
        output.push_str(text);
        output.push('\n');
    }
    plan::check(&output)?;
    Ok(output)
}

fn heading_id(heading: &str) -> Option<phase_id::PhaseId> {
    let rest = heading.strip_prefix("Phase ")?;
    let (digits, _) = rest.split_once(':')?;
    phase_id::read(digits)
}

fn phase_title(heading: &str) -> &str {
    let prefix = plan::PHASE_PREFIX.trim_start_matches("## ");
    if let Some(rest) = heading.strip_prefix(prefix)
        && let Some((number, title)) = rest.split_once(':')
        && number
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_digit())
        && (phase_id::read(number).is_some()
            || number
                .chars()
                .all(|character| character.is_ascii_alphanumeric()))
        && !title.trim().is_empty()
    {
        return title.trim();
    }
    heading
}
