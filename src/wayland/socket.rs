use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use smithay_client_toolkit::reexports::calloop::{
    Interest, LoopHandle, Mode, PostAction, generic::Generic,
};

use crate::ipc::{IpcCall, IpcHandlers, ipc_socket};

use super::WaylandState;

pub fn insert(handle: &LoopHandle<'static, WaylandState>, handlers: IpcHandlers) {
    let handlers = Arc::new(handlers);
    let source = Generic::new(listen(), Interest::READ, Mode::Level);

    handle
        .insert_source(source, move |_, listener, _state| {
            // a failed call only loses that call, the shell keeps running;
            // the call and its handler run on a worker so they never stall drawing
            if let Ok((stream, _)) = listener.accept() {
                let handlers = Arc::clone(&handlers);

                thread::spawn(move || {
                    if answer(stream, &handlers) {
                        crate::changes::mark_all();
                    }
                });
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

fn answer(mut stream: UnixStream, handlers: &IpcHandlers) -> bool {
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

    let reply = &reply.as_bytes()[..reply.len().min(MAX_REPLY_BYTES)];

    let _ = stream.write_all(reply);

    true
}
