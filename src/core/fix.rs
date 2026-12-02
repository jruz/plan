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

pub fn rebuild(source: &str) -> Result<String, Error> {
    let blocks = markdown::blocks(source, 0)?;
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
                    None => "PLAN",
                };
                section = Section::Other;
                acceptance_level = None;
            } else if level == HeadingLevel::H2 {
                acceptance_level = None;
                let heading = match text.strip_prefix("## ") {
                    Some(value) => value,
                    None => text,
                };
                if heading == "Blocker" {
                    section = Section::Blocker;
                } else if heading.starts_with("Accept")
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
                    phases.push(Phase {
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
                if heading.starts_with("Accept") {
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
            collect_items(phase, section, items)?;
        }
    }
    render(&phases, &blocker)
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
        let valid_parent = (text.starts_with("- [ ] ") || text.starts_with("- [x] "))
            && text.get(6..).is_some_and(|body| !body.trim().is_empty());
        for (index, task) in markdown::tasks(item.text)?.into_iter().enumerate() {
            if index == 0 && item.checked.is_some() && !valid_parent {
                continue;
            }
            let trimmed = task.text.trim();
            let body = flatten(trimmed);
            if body.is_empty() {
                continue;
            }
            let marker = if task.checked { "- [x] " } else { "- [ ] " };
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

fn render(phases: &[Phase], blocker: &str) -> Result<String, Error> {
    let mut output = String::from("# PLAN\n\n");
    let mut number: usize = 0;
    for phase in phases {
        if phase.todos.is_empty() || phase.criteria.is_empty() {
            continue;
        }
        number += 1;
        output.push_str("## Phase ");
        let digits = number.to_string();
        output.push_str(&digits);
        output.push_str(": ");
        output.push_str(&phase.title);
        output.push_str("\n\n### Todolist\n\n");
        let todos = phase.todos.join("\n");
        output.push_str(&todos);
        output.push_str("\n\n### Acceptance Criteria\n\n");
        let criteria = phase.criteria.join("\n");
        output.push_str(&criteria);
        let complete = phase
            .todos
            .iter()
            .chain(&phase.criteria)
            .all(|item| item.starts_with("- [x] "));
        for required in plan::REQUIRED_CRITERIA {
            let present = phase
                .criteria
                .iter()
                .any(|criterion| criterion.get(6..) == Some(required));
            if !present {
                let marker = if complete { "\n- [x] " } else { "\n- [ ] " };
                output.push_str(marker);
                output.push_str(required);
            }
        }
        output.push_str("\n\n");
    }
    output.push_str("## Blocker\n");
    if !blocker.is_empty() {
        output.push('\n');
        let text = blocker.trim_end();
        output.push_str(text);
        output.push('\n');
    }
    plan::check(&output)?;
    Ok(output)
}

fn phase_title(heading: &str) -> &str {
    if let Some(rest) = heading.strip_prefix("Phase ")
        && let Some((number, title)) = rest.split_once(':')
        && number
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_digit())
        && number
            .chars()
            .all(|character| character.is_ascii_alphanumeric())
        && !title.trim().is_empty()
    {
        return title.trim();
    }
    heading
}
