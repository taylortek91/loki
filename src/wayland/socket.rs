use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::{Duration, Instant};

use smithay_client_toolkit::reexports::calloop::{
    Interest, LoopHandle, Mode, PostAction, generic::Generic,
};

use crate::ipc::{IpcCall, IpcHandlers, ipc_socket};

use super::WaylandState;

pub fn insert(handle: &LoopHandle<'static, WaylandState>, handlers: IpcHandlers) {
    let source = Generic::new(listen(), Interest::READ, Mode::Level);

    handle
        .insert_source(source, move |_, listener, state| {
            // a failed call only loses that call, the shell keeps running.
            // handlers stay on the drawing thread like the docs promise, so
            // thread-local widget APIs work; keep them quick
            if let Ok((stream, _)) = listener.accept()
                && answer(stream, &handlers)
            {
                state.request_frames();
            }

            Ok(PostAction::Continue)
        })
        .expect("failed to insert ipc socket");
}

fn listen() -> UnixListener {
    let path = ipc_socket();

    // a socket that still answers belongs to another running shell
    if UnixStream::connect(&path).is_ok() {
        panic!("failed to listen: loki is already running");
    }

    // what is left is a leftover file from a shell that did not exit cleanly
    let _ = fs::remove_file(&path);

    let listener = UnixListener::bind(&path).expect("failed to create ipc socket");

    // only the user may reach the socket, even if the runtime folder is looser than it should be
    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));

    // the event loop only wakes this up when a client is waiting, so accept must never block
    listener
        .set_nonblocking(true)
        .expect("failed to make ipc socket non-blocking");

    listener
}

// a call is a handful of short lines; anything bigger is refused
const MAX_CALL_BYTES: usize = 64 * 1024;

const MAX_REPLY_BYTES: usize = 1024 * 1024;

const ANSWER_TIMEOUT: Duration = Duration::from_secs(1);

// only accept calls from this user's own processes
#[cfg(target_os = "linux")]
fn same_user(stream: &UnixStream) -> bool {
    let mut credentials: libc::ucred = unsafe { std::mem::zeroed() };
    let mut length = std::mem::size_of::<libc::ucred>() as libc::socklen_t;

    let result = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut credentials as *mut libc::ucred).cast(),
            &mut length,
        )
    };

    result == 0 && credentials.uid == unsafe { libc::getuid() }
}

fn answer(mut stream: UnixStream, handlers: &IpcHandlers) -> bool {
    #[cfg(target_os = "linux")]
    if !same_user(&stream) {
        return false;
    }

    let deadline = Instant::now() + ANSWER_TIMEOUT;

    // read until the client's sending side closes, with one total deadline:
    // a trickle of bytes must not keep the worker busy forever
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 1024];

    loop {
        let now = Instant::now();

        if now >= deadline {
            return false;
        }

        if stream.set_read_timeout(Some(deadline - now)).is_err() {
            return false;
        }

        match stream.read(&mut buffer) {
            Ok(0) => break,

            Ok(read) => {
                if bytes.len() + read > MAX_CALL_BYTES {
                    return false;
                }

                bytes.extend_from_slice(&buffer[..read]);
            }

            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(_) => return false,
        }
    }

    let Ok(text) = String::from_utf8(bytes) else {
        return false;
    };

    let Ok(call) = IpcCall::parse(&text) else {
        return false;
    };

    let reply = handlers.run(&call);

    if stream.set_write_timeout(Some(ANSWER_TIMEOUT)).is_err() {
        return false;
    }

    // cut on a whole character so the client never receives broken utf-8
    let mut limit = reply.len().min(MAX_REPLY_BYTES);

    while limit > 0 && !reply.is_char_boundary(limit) {
        limit -= 1;
    }

    let _ = stream.write_all(&reply.as_bytes()[..limit]);

    true
}
