use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{self, Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

use loki::ipc_socket;

use crate::{paths, run};

pub fn run() -> ExitCode {
    stop();

    // still running after the wait means run reports it, so there is no second error here
    run::run()
}

// matches the full path, so the shell `loki dev` runs under the same name is left alone
fn stop() {
    let shell = paths::shell();
    let shell = fs::canonicalize(&shell).unwrap_or(shell);

    let pids = matching_pids(&shell);

    if pids.is_empty() {
        return;
    }

    let mut signalled = false;

    for pid in pids {
        if terminate(pid) {
            signalled = true;
        } else {
            eprintln!("failed to stop process {pid}");
        }
    }

    if signalled {
        wait_until_stopped();
    }
}

// use a pidfd where the kernel has one, so a reused pid can never be signalled
fn terminate(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    if let Some(result) = terminate_pidfd(pid) {
        return result;
    }

    match Command::new("kill")
        .arg("-TERM")
        .arg(pid.to_string())
        .status()
    {
        Ok(status) => status.success(),

        Err(error) => {
            eprintln!("failed to run kill: {error}");

            false
        }
    }
}

#[cfg(target_os = "linux")]
fn terminate_pidfd(pid: u32) -> Option<bool> {
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) };

    if fd < 0 {
        let error = std::io::Error::last_os_error();

        return match error.raw_os_error() {
            Some(libc::ESRCH) => Some(false),
            _ => None,
        };
    }

    let sent = unsafe {
        libc::syscall(
            libc::SYS_pidfd_send_signal,
            fd,
            libc::SIGTERM,
            std::ptr::null::<libc::c_void>(),
            0,
        )
    } == 0;

    let error = std::io::Error::last_os_error();

    unsafe { libc::close(fd as libc::c_int) };

    if sent {
        Some(true)
    } else if error.raw_os_error() == Some(libc::ESRCH) {
        Some(false)
    } else {
        None
    }
}

fn matching_pids(shell: &Path) -> Vec<u32> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };

    let self_pid = process::id();
    let mut pids = Vec::new();

    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };

        if pid == self_pid {
            continue;
        }

        let Ok(exe) = fs::read_link(entry.path().join("exe")) else {
            continue;
        };

        if matches_exe(&exe, shell) {
            pids.push(pid);
        }
    }

    pids.sort_unstable();

    pids
}

// a replaced binary shows up as "path (deleted)" in /proc/[pid]/exe
fn matches_exe(exe: &Path, shell: &Path) -> bool {
    if exe == shell {
        return true;
    }

    let bytes = exe.as_os_str().as_bytes();
    let bytes = bytes.strip_suffix(b" (deleted)").unwrap_or(bytes);

    Path::new(OsStr::from_bytes(bytes)) == shell
}

/*
 * kill only sends the signal, the old shell takes a moment to exit,
 * and a new shell started before then would refuse to run
 */
fn wait_until_stopped() {
    let deadline = Instant::now() + Duration::from_secs(3);

    // the socket stops answering once the old shell has exited
    while UnixStream::connect(ipc_socket()).is_ok() && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_matches_exact_and_deleted_paths() {
        let shell = Path::new("/home/user/.cache/loki/loki-shell");

        assert!(matches_exe(shell, shell));

        assert!(matches_exe(
            Path::new("/home/user/.cache/loki/loki-shell (deleted)"),
            shell
        ));

        assert!(!matches_exe(
            Path::new("/home/user/.cache/loki/loki-shell-old"),
            shell
        ));

        assert!(!matches_exe(Path::new("/tmp/loki-shell"), shell));
    }
}
