use std::sync::LazyLock;
use std::time::Duration;

use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::fdo::{RequestNameFlags, RequestNameReply};

use super::{Argument, Value, convert};

// a hung desktop service must fail the call instead of freezing the shell
const METHOD_TIMEOUT: Duration = Duration::from_secs(2);

/*
 * one connection per bus for the whole program, every service thread shares
 * it; none when the bus could not be reached, and then every call answers
 * with nothing. it is tried once, so a bus that starts later needs a restart
 */
static SESSION: LazyLock<Option<Connection>> = LazyLock::new(|| {
    Builder::session()
        .ok()?
        .method_timeout(METHOD_TIMEOUT)
        .build()
        .ok()
});

static SYSTEM: LazyLock<Option<Connection>> = LazyLock::new(|| {
    Builder::system()
        .ok()?
        .method_timeout(METHOD_TIMEOUT)
        .build()
        .ok()
});

#[derive(Clone, Copy)]
/// one connection to a d-bus socket, shared by every service that talks to it.
pub struct Bus {
    pub(crate) connection: Option<&'static Connection>,
}

impl Bus {
    /// the user's own programs: media players, notifications, the tray
    pub fn session() -> Self {
        Self {
            connection: SESSION.as_ref(),
        }
    }

    /// programs shared by every user: NetworkManager, UPower, logind
    pub fn system() -> Self {
        Self {
            connection: SYSTEM.as_ref(),
        }
    }

    /*
     * a failed call gives Value::Nothing instead of panicking,
     * because a player or network service that is not running is normal
     */
    /// calls a method and gives back its first answer, `Nothing` when it failed.
    pub fn call(
        &self,
        destination: &str,
        path: &str,
        interface: &str,
        method: &str,
        arguments: &[Argument],
    ) -> Value {
        let Some(connection) = self.connection else {
            return Value::Nothing;
        };

        let reply = if arguments.is_empty() {
            connection.call_method(Some(destination), path, Some(interface), method, &())
        } else {
            let body = convert::body(arguments);

            connection.call_method(Some(destination), path, Some(interface), method, &body)
        };

        let Ok(reply) = reply else {
            return Value::Nothing;
        };

        let mut values = convert::arguments(&reply);

        // most methods answer with one value, so it comes back on its own
        match values.len() {
            0 => Value::Nothing,
            1 => values.remove(0),
            _ => Value::List(values),
        }
    }

    /// reads one property of an object.
    pub fn property(&self, destination: &str, path: &str, interface: &str, name: &str) -> Value {
        let arguments = [Argument::from(interface), Argument::from(name)];

        self.call(
            destination,
            path,
            "org.freedesktop.DBus.Properties",
            "Get",
            &arguments,
        )
    }

    /// writes one property of an object.
    pub fn set_property(
        &self,
        destination: &str,
        path: &str,
        interface: &str,
        name: &str,
        value: Argument,
    ) {
        // a property can be of any kind, so the new value travels as a variant
        let arguments = [
            Argument::from(interface),
            Argument::from(name),
            Argument::Variant(Box::new(value)),
        ];

        self.call(
            destination,
            path,
            "org.freedesktop.DBus.Properties",
            "Set",
            &arguments,
        );
    }

    /// sent to everyone watching, and a failed send only means nobody hears it
    pub fn emit(&self, path: &str, interface: &str, name: &str, arguments: &[Argument]) {
        let Some(connection) = self.connection else {
            return;
        };

        if arguments.is_empty() {
            let _ = connection.emit_signal(None::<&str>, path, interface, name, &());

            return;
        }

        let body = convert::body(arguments);

        let _ = connection.emit_signal(None::<&str>, path, interface, name, &body);
    }

    /// false when another program already owns the name, loki never takes it from them
    pub fn own(&self, name: &str) -> bool {
        let Some(connection) = self.connection else {
            return false;
        };

        let flags = RequestNameFlags::DoNotQueue.into();

        let reply = connection.request_name_with_flags(name, flags);

        matches!(
            reply,
            Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner)
        )
    }
}
