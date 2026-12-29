mod commands;
mod core;
mod utils;

use std::{path, process::ExitCode};

use clap::Parser as _;
use commands::{check, example, fix, insert, move_phase, prune, remove, reviewer, skill, version};
use utils::{phase_id, replace_file};

const PLAN_FILE: &str = "PLAN.md";

#[derive(Debug, clap::Parser)]
#[command(version = version::text(), about = "Work with PLAN.md files")]
struct Arguments {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, clap::Subcommand)]
enum Command {
    #[command(about = "Validate PLAN.md without changing it")]
    Check {
        #[arg(long, conflicts_with = "json_schema")]
        json: bool,
        #[arg(long)]
        json_schema: bool,
    },
    #[command(about = "Print the canonical plan example")]
    Example {
        #[arg(long, default_value = "human")]
        reviewer: reviewer::Reviewer,
    },
    #[command(flatten)]
    Modify(EditCommand),
    #[command(subcommand, about = "Manage the bundled plan-md skill")]
    Skill(skill::Command),
    #[command(about = "Show version and build metadata")]
    Version,
}

#[derive(Debug, clap::Subcommand)]
enum EditCommand {
    #[command(
        about = "Rebuild PLAN.md, discarding unrecognized content",
        long_about = "Rebuild PLAN.md, discarding unrecognized content. Backs up PLAN.md before writing changes."
    )]
    Fix {
        #[arg(
            long,
            help = "Keep the original plan as an inert reference and import plain acceptance bullets"
        )]
        keep_context: bool,
        #[arg(long, help = "Print the proposed plan without writing it")]
        dry_run: bool,
    },
    #[command(about = "Insert a phase and renumber later phases", group(clap::ArgGroup::new("phase-input").required(true).args(["title", "from"])))]
    Insert {
        #[arg(value_parser = phase_id::parse)]
        position: phase_id::PhaseId,
        title: Option<String>,
        #[arg(
            long,
            value_name = "FILE",
            help = "Import one phase from a Markdown file"
        )]
        from: Option<path::PathBuf>,
        #[arg(long, help = "Print the proposed plan without writing it")]
        dry_run: bool,
    },
    #[command(about = "Move a phase to its final position and renumber affected phases")]
    Move {
        #[arg(help = "Current phase ID (N or N.N)")]
        #[arg(value_parser = phase_id::parse)]
        from: phase_id::PhaseId,
        #[arg(help = "Final phase ID (N or N.N)")]
        #[arg(value_parser = phase_id::parse)]
        to: phase_id::PhaseId,
        #[arg(long, help = "Print the proposed plan without writing it")]
        dry_run: bool,
    },
    #[command(
        about = "Remove completed phases and renumber the rest",
        long_about = "Remove completed phases and renumber the rest. Backs up PLAN.md before writing changes."
    )]
    Prune {
        #[arg(
            long,
            help = "Also remove checked todos from unfinished phases, keeping at least one todo"
        )]
        todos: bool,
        #[arg(long, help = "Print the proposed plan without writing it")]
        dry_run: bool,
    },
    #[command(about = "Remove a phase and renumber later phases")]
    Remove {
        #[arg(help = "Phase ID (N or N.N)")]
        #[arg(value_parser = phase_id::parse)]
        position: phase_id::PhaseId,
        #[arg(long, help = "Print the proposed plan without writing it")]
        dry_run: bool,
    },
    #[command(about = "Change the plan reviewer")]
    Reviewer {
        reviewer: reviewer::Reviewer,
        #[arg(long, help = "Print the proposed plan without writing it")]
        dry_run: bool,
    },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let file = path::Path::new(PLAN_FILE);
    let result = match Arguments::parse().command {
        Some(Command::Example { reviewer }) => {
            print!("{}", example::run(reviewer));
            return ExitCode::SUCCESS;
        }
        Some(Command::Check { json, json_schema }) => {
            if json_schema {
                println!("{}", check::SCHEMA);
                return ExitCode::SUCCESS;
            }
            let result = check::run(file).await;
            if json {
                let report = check::report(&result);
                match serde_json::to_string(&report) {
                    Ok(output) => println!("{output}"),
                    Err(error) => {
                        eprintln!("{error}");
                        return ExitCode::from(2);
                    }
                }
            }
            return match result {
                Ok((_, issues)) if issues.is_empty() => ExitCode::SUCCESS,
                Ok((_, issues)) => {
                    if !json {
                        for issue in issues {
                            let text = check::diagnostic_text(issue);
                            eprintln!("{text}");
                        }
                    }
                    ExitCode::FAILURE
                }
                Err(error) => {
                    if !json {
                        eprintln!("{PLAN_FILE}:{error}");
                    }
                    ExitCode::from(2)
                }
            };
        }
        Some(Command::Modify(command)) => edit_plan(file, command).await,
        Some(Command::Skill(command)) => {
            let (destinations, dry_run) = match skill::destinations(command) {
                Ok(options) => options,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            let action = if dry_run {
                "Would install"
            } else {
                "Installed"
            };
            for root in destinations {
                match skill::run(root, dry_run).await {
                    Ok(target) => println!("{action}: {}", target.display()),
                    Err(error) => {
                        eprintln!("{error}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            return ExitCode::SUCCESS;
        }
        Some(Command::Version) => {
            let output = version::run();
            print!("{}", output.text);
            let code = u8::from(!output.success);
            return ExitCode::from(code);
        }
        None => return ExitCode::SUCCESS,
    };
    match result {
        Ok(replace_file::Outcome::NoChange) => ExitCode::SUCCESS,
        Ok(replace_file::Outcome::Preview(updated)) => {
            print!("{updated}");
            ExitCode::SUCCESS
        }
        Ok(replace_file::Outcome::Saved(path)) => {
            println!("Backup: {}", path.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{PLAN_FILE}:{error}");
            ExitCode::FAILURE
        }
    }
}

async fn edit_plan(
    file: &path::Path,
    command: EditCommand,
) -> Result<replace_file::Outcome, String> {
    match command {
        EditCommand::Reviewer { reviewer, dry_run } => {
            let edit = edit_mode(dry_run);
            let result = reviewer::run(file, edit, reviewer).await;
            edit_result(result)
        }
        EditCommand::Fix {
            dry_run,
            keep_context,
        } => {
            let mode = edit_mode(dry_run);
            let result = fix::run(file, mode, keep_context).await;
            edit_result(result)
        }
        EditCommand::Insert {
            position,
            title,
            from,
            dry_run,
        } => insert_phase(file, position, title, from, dry_run).await,
        EditCommand::Move { from, to, dry_run } => {
            let mode = edit_mode(dry_run);
            let result = move_phase::run(file, from, to, mode).await;
            edit_result(result)
        }
        EditCommand::Prune { dry_run, todos } => {
            let mode = edit_mode(dry_run);
            let result = prune::run(file, mode, todos).await;
            edit_result(result)
        }
        EditCommand::Remove { position, dry_run } => {
            let mode = edit_mode(dry_run);
            let result = remove::run(file, position, mode).await;
            edit_result(result)
        }
    }
}

async fn insert_phase(
    file: &path::Path,
    position: phase_id::PhaseId,
    title: Option<String>,
    from: Option<path::PathBuf>,
    dry_run: bool,
) -> Result<replace_file::Outcome, String> {
    let mode = edit_mode(dry_run);
    let (title, from) = (title.as_deref(), from.as_deref());
    let result = insert::run(file, position, title, from, mode).await;
    edit_result(result)
}

fn edit_mode(dry_run: bool) -> replace_file::Mode {
    if dry_run {
        replace_file::Mode::Preview
    } else {
        replace_file::Mode::Apply
    }
}

fn edit_result(
    result: Result<replace_file::Outcome, impl std::fmt::Display>,
) -> Result<replace_file::Outcome, String> {
    match result {
        Ok(outcome) => Ok(outcome),
        Err(error) => {
            let message = error.to_string();
            Err(message)
        }
    }
}
