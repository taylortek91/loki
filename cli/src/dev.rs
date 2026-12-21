use std::io;
use std::path::Path;
use std::process::{Child, Command, ExitCode};

use crate::cargo;
use crate::{paths, project, watch};

pub fn run() -> ExitCode {
    let config = paths::config();
    let mut project = project::prepare(&config);

    let source = config.join("src");

    let mut shell = Shell::new();

    loop {
        if !project.join("Cargo.toml").exists() {
            project = project::prepare(&config);
        }

        // taken before building, so a save during the build still starts another one
        let before = watch::snapshot(&source);

        // a failed build keeps the old shell on screen while the error is fixed
        match cargo::build(&project) {
            Ok(true) => shell.start(&project),
            Ok(false) => {}
            Err(error) => {
                eprintln!("{error}");

                return ExitCode::FAILURE;
            }
        }

        watch::wait_for_change(&source, before, || shell.reap());

        println!("change found, rebuilding");
    }
}

// the running shell is killed and reaped on drop; pdeathsig also stops it
// when loki is killed by a signal, such as SIGTERM or SIGKILL
struct Shell(Option<Child>);

impl Shell {
    fn new() -> Self {
        Self(None)
    }

    fn start(&mut self, project: &Path) {
        self.stop();

        let binary = cargo::binary(project);

        match spawn(&binary) {
            Ok(child) => self.0 = Some(child),
            Err(error) => eprintln!("failed to start {}: {error}", binary.display()),
        }
    }

    fn stop(&mut self) {
        let Some(mut child) = self.0.take() else {
            return;
        };

        let _ = child.kill();

        // waiting collects the exit status so the old shell does not linger as a zombie
        let _ = child.wait();
    }

    fn reap(&mut self) {
        let exited = match self.0.as_mut() {
            Some(child) => match child.try_wait() {
                Ok(Some(status)) => Some(status),
                _ => None,
            },
            None => None,
        };

        if let Some(status) = exited {
            self.0 = None;

            println!("shell exited ({status})");
        }
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn(binary: &Path) -> io::Result<Child> {
    let mut command = Command::new(binary);

    #[cfg(target_os = "linux")]
    unsafe {
        use std::ffi::c_ulong;
        use std::os::unix::process::CommandExt;

        const PR_SET_PDEATHSIG: i32 = 1;
        const SIGTERM: i32 = 15;

        unsafe extern "C" {
            fn prctl(option: i32, ...) -> i32;
            fn getppid() -> i32;
        }

        let parent = std::process::id() as i32;

        command.pre_exec(move || {
            if prctl(PR_SET_PDEATHSIG, SIGTERM as c_ulong) == -1 {
                return Err(io::Error::last_os_error());
            }

            // close the race where the parent died before prctl took effect
            if getppid() != parent {
                return Err(io::Error::other("parent exited before pdeathsig"));
            }

            Ok(())
        });
    }

    command.spawn()
}
