use std::{env, fs, io, io::Write as _, path};

const SKILL: &str = include_str!("../../skills/plan-md/SKILL.md");

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot determine home directory")]
    Home,
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Join(#[from] tokio::task::JoinError),
    #[error(transparent)]
    Persist(#[from] tempfile::PersistError),
}

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    #[command(
        about = "Install or update the bundled plan-md skill",
        group(clap::ArgGroup::new("destination").required(true).multiple(true).args(["claude", "codex", "path"]))
    )]
    Install {
        #[arg(long, help = "Install under ~/.claude/skills")]
        claude: bool,
        #[arg(long, help = "Install under ~/.agents/skills")]
        codex: bool,
        #[arg(
            long,
            value_name = "SKILLS_DIR",
            help = "Install under a custom skills directory"
        )]
        path: Option<path::PathBuf>,
        #[arg(long, help = "Print destinations without writing files")]
        dry_run: bool,
    },
}

pub fn destinations(command: Command) -> Result<(Vec<path::PathBuf>, bool), Error> {
    let Command::Install {
        claude,
        codex,
        path,
        dry_run,
    } = command;
    let mut destinations = Vec::new();
    if claude || codex {
        let home = env::home_dir().ok_or(Error::Home)?;
        if claude {
            let claude_dir = home.join(".claude/skills");
            destinations.push(claude_dir);
        }
        if codex {
            let codex_dir = home.join(".agents/skills");
            destinations.push(codex_dir);
        }
    }
    destinations.extend(path);
    Ok((destinations, dry_run))
}

#[tracing::instrument]
pub async fn run(root: path::PathBuf, dry_run: bool) -> Result<path::PathBuf, Error> {
    let directory = root.join("plan-md");
    let file = directory.join("SKILL.md");
    if dry_run {
        return Ok(file);
    }
    tokio::task::spawn_blocking(move || install(&directory, file)).await?
}

fn install(directory: &path::Path, file: path::PathBuf) -> Result<path::PathBuf, Error> {
    fs::create_dir_all(directory)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    let bytes = SKILL.as_bytes();
    temporary.write_all(bytes)?;
    temporary.persist(&file)?;
    Ok(file)
}
