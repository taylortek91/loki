use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::{MatchRule, Message};

use super::{Argument, Bus, Value, convert};

/// a call another program made to loki, waiting for its answer
pub struct Method {
    pub(crate) connection: &'static Connection,

    pub(crate) message: Message,

    pub(crate) name: String,

    pub(crate) arguments: Vec<Value>,
}

// empty when the bus could not be reached
pub struct Methods {
    connection: Option<&'static Connection>,

    messages: Option<MessageIterator>,
}

impl Method {
    /// the method's name, like Get or Set.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// what it answered, in the order the interface declares them.
    pub fn arguments(&self) -> &[Value] {
        &self.arguments
    }

    /// a failed reply means the caller already left, so there is nobody to tell
    pub fn reply(&self, arguments: &[Argument]) {
        let header = self.message.header();

        if arguments.is_empty() {
            let _ = self.connection.reply(&header, &());

            return;
        }

        let body = convert::body(arguments);

        let _ = self.connection.reply(&header, &body);
    }
}

impl Bus {
    /*
     * waits for each call to this path and interface,
     * so call it from a service thread, and before own(),
     * so the first calls are not missed
     */
    /// every method an object offers on this interface.
    pub fn methods(&self, path: &str, interface: &str) -> Methods {
        let rule = (|| {
            Some(
                MatchRule::builder()
                    .msg_type(Type::MethodCall)
                    .path(path)
                    .ok()?
                    .interface(interface)
                    .ok()?
                    .build(),
            )
        })();

        let Some(rule) = rule else {
            return Methods {
                connection: self.connection,
                messages: None,
            };
        };

        let messages = self
            .connection
            .and_then(|connection| MessageIterator::for_match_rule(rule, connection, None).ok());

        Methods {
            connection: self.connection,
            messages,
        }
    }
}

impl Iterator for Methods {
    type Item = Method;

    fn next(&mut self) -> Option<Method> {
        loop {
            // nothing to wait on without a bus
            let (Some(connection), Some(messages)) = (self.connection, self.messages.as_mut())
            else {
                return None;
            };

            // a message that fails to read is skipped, the next one may be fine
            let Ok(message) = messages.next()? else {
                continue;
            };

            let name = message.header().member().map(|name| name.to_string());

            let method = Method {
                connection,

                name: name.unwrap_or_default(),
                arguments: convert::arguments(&message),

                message,
            };

            return Some(method);
        }
    }
}
