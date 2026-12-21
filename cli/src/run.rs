use std::fs::{self, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::Duration;

use loki::ipc_socket;

use crate::paths;

// only starts what `loki compile` made, building is always the user's choice
pub fn run() -> ExitCode {
    let shell = paths::shell();

    if !shell.exists() {
        eprintln!("no compiled shell yet, run `loki compile` first");

        return ExitCode::FAILURE;
    }

    // the shell's own "already running" error goes to the log, so it is checked here
    if UnixStream::connect(ipc_socket()).is_ok() {
        eprintln!("loki is already running, use `loki restart` to restart it");

        return ExitCode::FAILURE;
    }

    let log_path = paths::cache().join("loki-shell.log");

    if let Some(parent) = log_path.parent() {
        fs::create_dir_all(parent).expect("failed to create cache folder");
    }

    let stderr = match OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(&log_path)
    {
        Ok(file) => Stdio::from(file),
        Err(error) => {
            eprintln!(
                "warning: failed to open {} for shell errors: {error}",
                log_path.display()
            );

            Stdio::null()
        }
    };

    /*
     * its own process group keeps ctrl+c and closing the terminal
     * away from the shell, and a closed terminal would make prints fail
     */
    let started = Command::new(&shell)
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(stderr)
        .spawn();

    let mut child = match started {
        Ok(child) => child,
        Err(error) => {
            eprintln!("failed to run {}: {error}", shell.display());

            return ExitCode::FAILURE;
        }
    };

    // a panic during startup would otherwise be hidden in the log until the user looks
    thread::sleep(Duration::from_millis(250));

    match child.try_wait() {
        Ok(None) => ExitCode::SUCCESS,

        Ok(Some(status)) => {
            eprintln!("loki shell exited during startup: {status}");
            eprintln!("see {} for errors", log_path.display());

            ExitCode::FAILURE
        }

        Err(error) => {
            eprintln!("failed to check loki shell: {error}");
            eprintln!("see {} for errors", log_path.display());

            ExitCode::FAILURE
        }
    }
}
