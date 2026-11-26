//! Development tasks, run through the cargo aliases in `.cargo/config.toml`:
//!
//! - `cargo verify`: formatting, lints and tests (run before committing)
//! - `cargo build-ui`: builds `ui/` with imp into `ui/dist`, which `build.rs`
//!   embeds into the server
//! - `cargo dev`: builds the UI and starts mock-sso with a seeded user
//! - `cargo smoke`: starts mock-sso on a free port and runs
//!   `scripts/smoke-test.sh` against it

use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf()
}

/// The variables cargo sets for the xtask itself. Passed on, they change the
/// environment of the build scripts of the dependencies, and cargo rebuilds
/// them on every run.
fn is_package_variable_of_xtask(name: &str) -> bool {
    name.starts_with("CARGO_PKG_")
        || name.starts_with("CARGO_MANIFEST_")
        || matches!(
            name,
            "CARGO_CRATE_NAME" | "CARGO_BIN_NAME" | "CARGO_PRIMARY_PACKAGE"
        )
}

fn cargo_command(args: &[&str], cwd: &Path) -> Command {
    println!("> cargo {}", args.join(" "));
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let mut command = Command::new(cargo);
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(is_package_variable_of_xtask) {
            command.env_remove(name);
        }
    }
    command.args(args).current_dir(cwd);
    command
}

fn cargo(args: &[&str], cwd: &Path) -> bool {
    cargo_command(args, cwd)
        .status()
        .is_ok_and(|status| status.success())
}

fn imp_build() -> bool {
    println!("> imp build");
    match Command::new("imp")
        .arg("build")
        .current_dir(root().join("ui"))
        .status()
    {
        Ok(status) => status.success(),
        Err(err) => {
            eprintln!("Failed to run imp: {err}");
            false
        }
    }
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .expect("no free port")
}

fn smoke(root: &Path) -> bool {
    if !cargo(
        &[
            "build",
            "--quiet",
            "--profile",
            "fast",
            "--package",
            "mock-sso",
        ],
        root,
    ) {
        return false;
    }
    let port = free_port();
    let binary = root.join("target").join("fast").join("mock-sso");
    let Ok(mut server) = Command::new(binary)
        .args(["--port", &port.to_string()])
        .env("MOCK_SSO_NO_UPDATE_CHECK", "1")
        .stdout(Stdio::null())
        .spawn()
    else {
        eprintln!("Failed to start mock-sso");
        return false;
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    while TcpStream::connect(("127.0.0.1", port)).is_err() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    let base_url = format!("http://localhost:{port}");
    println!("> scripts/smoke-test.sh {base_url}");
    let passed = Command::new("bash")
        .arg(root.join("scripts").join("smoke-test.sh"))
        .arg(&base_url)
        .status()
        .is_ok_and(|status| status.success());
    let _ = server.kill();
    let _ = server.wait();
    passed
}

fn main() -> ExitCode {
    let task = std::env::args().nth(1).unwrap_or_default();
    let root = root();
    let ok = match task.as_str() {
        "verify" => {
            cargo(&["fmt", "--all", "--check"], &root)
                && cargo(
                    &[
                        "clippy",
                        "--workspace",
                        "--all-targets",
                        "--",
                        "-D",
                        "warnings",
                    ],
                    &root,
                )
                && cargo(&["test", "--workspace"], &root)
        }
        "build-ui" => imp_build(),
        "dev" => {
            imp_build()
                && cargo(
                    &[
                        "run",
                        "--quiet",
                        "--profile",
                        "fast",
                        "--package",
                        "mock-sso",
                        "--",
                        "--user",
                        "ada.lovelace@example.com",
                    ],
                    &root,
                )
        }
        "smoke" => smoke(&root),
        _ => {
            eprintln!("Usage: cargo xtask <verify|build-ui|dev|smoke>");
            false
        }
    };
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
