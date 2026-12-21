use std::collections::HashMap;
use std::env;
use std::io::{self, Write};
use std::path::PathBuf;

/// one `loki ipc call`, ready to hand to a handler.
pub struct IpcCall {
    pub(crate) name: String,

    pub(crate) arguments: Vec<String>,
}

type Handler = fn(&[String]) -> String;

#[derive(Default)]
pub struct IpcHandlers {
    pub by_name: HashMap<String, Handler>,
}

impl IpcCall {
    /// a call of this handler with these arguments.
    pub fn new(name: &str, arguments: &[String]) -> Self {
        Self {
            name: String::from(name),
            arguments: arguments.to_vec(),
        }
    }

    /// the name goes on the first line, then each argument on its own line
    pub fn write(&self, writer: &mut impl Write) -> io::Result<()> {
        writeln!(writer, "{}", self.name)?;

        for argument in &self.arguments {
            writeln!(writer, "{argument}")?;
        }

        Ok(())
    }

    // parses the lines a client sent after its sending side closed
    pub(crate) fn parse(input: &str) -> io::Result<Self> {
        let mut lines = input.lines();

        let Some(name) = lines.next() else {
            return Err(io::ErrorKind::UnexpectedEof.into());
        };

        let arguments = lines.map(String::from).collect();

        Ok(Self {
            name: String::from(name),
            arguments,
        })
    }
}

impl IpcHandlers {
    pub fn insert(&mut self, name: &str, handler: Handler) {
        self.by_name.insert(String::from(name), handler);
    }

    // the reply is whatever the handler returns, so an unknown name answers in words too
    pub fn run(&self, call: &IpcCall) -> String {
        let Some(handler) = self.by_name.get(&call.name) else {
            return format!("no handler named {}", call.name);
        };

        // a panicking handler must only lose that call, not take the shell down
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(&call.arguments)))
            .unwrap_or_else(|_| String::from("handler panicked"))
    }
}

/// where the shell listens for calls, inside the runtime directory.
pub fn ipc_socket() -> PathBuf {
    // every wayland session sets this, and it is private to the logged in user
    let runtime_directory =
        env::var_os("XDG_RUNTIME_DIR").expect("failed to find socket: XDG_RUNTIME_DIR is not set");

    PathBuf::from(runtime_directory).join("loki.sock")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_name_and_arguments_from_lines() {
        let call = IpcCall::parse("volume\n50\nup\n").expect("failed to parse");

        assert_eq!(call.name, "volume");
        assert_eq!(call.arguments, vec!["50", "up"]);
    }

    #[test]
    fn a_panicking_handler_only_loses_its_call() {
        fn boom(_: &[String]) -> String {
            panic!("boom");
        }

        let mut handlers = IpcHandlers::default();
        handlers.insert("boom", boom);

        let call = IpcCall::new("boom", &[]);

        assert_eq!(handlers.run(&call), "handler panicked");
    }
}
