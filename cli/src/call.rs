use std::io::{self, Read};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::process::ExitCode;
use std::time::Duration;

use loki::{IpcCall, ipc_socket};

pub fn run(name: &str, arguments: &[String]) -> ExitCode {
    // a newline would split one argument into two on the shell's side, and a
    // carriage return is dropped when lines are read back
    let has_control = |text: &str| text.contains('\n') || text.contains('\r');
    let has_bad_argument = arguments.iter().any(|argument| has_control(argument));

    if has_control(name) || has_bad_argument {
        eprintln!("failed to call: names and arguments can't contain newlines");

        return ExitCode::FAILURE;
    }

    let Ok(stream) = UnixStream::connect(ipc_socket()) else {
        eprintln!("failed to call: loki is not running");

        return ExitCode::FAILURE;
    };

    let call = IpcCall::new(name, arguments);

    let reply = match send(stream, &call) {
        Ok(reply) => reply,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ) =>
        {
            eprintln!("failed to call: the shell did not answer in time");

            return ExitCode::FAILURE;
        }

        Err(_) => {
            eprintln!("failed to call: the shell closed the connection");

            return ExitCode::FAILURE;
        }
    };

    println!("{}", reply.trim_end_matches('\n'));

    ExitCode::SUCCESS
}

fn send(mut stream: UnixStream, call: &IpcCall) -> io::Result<String> {
    // a handler that hangs must not block the terminal forever
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;

    call.write(&mut stream)?;

    // closing our sending side is how the shell knows the call is complete
    stream.shutdown(Shutdown::Write)?;

    let mut reply = String::new();

    stream.read_to_string(&mut reply)?;

    Ok(reply)
}
