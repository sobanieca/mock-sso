//! `mock-sso skill`: prints the instructions for AI agents, or writes them as
//! a skill with `--init`.

use crate::settings::home_dir;
use std::path::{Path, PathBuf};

pub const SKILL: &str = include_str!("templates/SKILL.md");
const TARGETS: [(&str, &str); 2] = [
    (".agents/skills/mock-sso/SKILL.md", "Codex, Cursor"),
    (".claude/skills/mock-sso/SKILL.md", "Claude Code, Cursor"),
];

/// The skill without its front matter.
pub fn instructions() -> &'static str {
    SKILL
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map(|(_, body)| body.trim_start())
        .unwrap_or(SKILL)
}

/// The root of the git repository around the current folder, else the home
/// folder (the skill is then for every project).
fn skill_root() -> Result<(PathBuf, bool), String> {
    let home = home_dir();
    let mut dir =
        std::env::current_dir().map_err(|err| format!("cannot read the current folder: {err}"))?;
    loop {
        if dir.join(".git").exists() {
            return Ok((dir, false));
        }
        if Some(&dir) == home.as_ref() || !dir.pop() {
            break;
        }
    }
    let home = home.ok_or("Not in a git repository and HOME is not set - set HOME")?;
    Ok((home, true))
}

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
    }
    std::fs::write(path, content).map_err(|err| format!("{}: {err}", path.display()))
}

pub fn execute(args: &[String]) -> Result<(), String> {
    match args {
        [] => {
            print!("{}", instructions());
            Ok(())
        }
        [flag] if flag == "--init" => init(),
        _ => Err("Usage: mock-sso skill [--init]".to_string()),
    }
}

fn init() -> Result<(), String> {
    let (root, global) = skill_root()?;
    for (path, _) in TARGETS {
        let file = root.join(path);
        if file.exists() {
            return Err(format!(
                "{} exists - remove it to write the skill again",
                file.display()
            ));
        }
    }
    if global {
        println!(
            "Not in a git repository - writing the skill to {} for all projects",
            root.display()
        );
    }
    for (path, read_by) in TARGETS {
        write_file(&root.join(path), SKILL)?;
        println!("Wrote {path}  ({read_by})");
    }
    println!();
    println!("Try: /mock-sso add OIDC login to this app and test it");
    Ok(())
}
