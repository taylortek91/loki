mod device;

use std::thread;
use std::time::Duration;

use crate::services::worker;
use crate::{Argument, Bus, Service, Value};

pub use device::BluetoothDevice;

const BLUEZ: &str = "org.bluez";
const ADAPTER: &str = "org.bluez.Adapter1";
const DEVICE: &str = "org.bluez.Device1";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";

#[derive(Default, PartialEq)]
/// the bluetooth radio and the devices it knows about.
pub struct Bluetooth {
    // none when the machine has no bluetooth or bluez isn't running
    adapter: Option<String>,

    powered: bool,

    scanning: bool,

    devices: Vec<BluetoothDevice>,
}

/*
 * polled, one call lists the adapter and every device at once,
 * which is simpler than following each device's own signals
 */
impl Service for Bluetooth {
    fn new() -> Self {
        // start empty; the listener fills it without blocking a frame
        Self::default()
    }

    fn interval() -> Duration {
        Duration::from_secs(2)
    }

    fn update(&mut self) -> bool {
        let fresh = Self::query();

        if fresh == *self {
            return false;
        }

        *self = fresh;

        true
    }

    fn listen() {
        loop {
            let fresh = Self::query();

            let mut bluetooth = Self::write();

            if *bluetooth == fresh {
                bluetooth.quiet();
            } else {
                *bluetooth = fresh;
            }

            drop(bluetooth);

            thread::sleep(Self::interval());
        }
    }
}

impl Bluetooth {
    // read from scratch, with no lock held across the D-Bus call
    fn query() -> Self {
        let mut bluetooth = Self::default();

        let objects = Bus::system().call(BLUEZ, "/", OBJECT_MANAGER, "GetManagedObjects", &[]);

        let Value::Map(objects) = objects else {
            return bluetooth;
        };

        for (path, interfaces) in &objects {
            let adapter = interfaces.get(ADAPTER);

            // the first adapter wins, most machines only have one
            if adapter != &Value::Nothing && bluetooth.adapter.is_none() {
                bluetooth.adapter = Some(path.clone());

                bluetooth.powered = adapter.get("Powered").bool();
                bluetooth.scanning = adapter.get("Discovering").bool();
            }

            if interfaces.get(DEVICE) != &Value::Nothing {
                bluetooth
                    .devices
                    .push(BluetoothDevice::from_interfaces(path, interfaces));
            }
        }

        // connected first, then paired, then by name
        bluetooth.devices.sort_by_key(|device| {
            let order = (!device.connected, !device.paired);

            (order, device.name.to_lowercase())
        });

        bluetooth
    }
}

impl Bluetooth {
    /// whether this machine has a bluetooth radio at all.
    pub fn available(&self) -> bool {
        self.adapter.is_some()
    }

    /// whether the radio is on.
    pub fn powered(&self) -> bool {
        self.powered
    }

    /// whether it is looking for devices.
    pub fn scanning(&self) -> bool {
        self.scanning
    }

    /// the devices known, connected or not.
    pub fn devices(&self) -> &[BluetoothDevice] {
        &self.devices
    }

    /// turns the radio on or off.
    pub fn set_powered(powered: bool) {
        worker::run(move || {
            let Some(adapter) = adapter() else {
                return;
            };

            let value = Argument::from(powered);

            Bus::system().set_property(BLUEZ, &adapter, ADAPTER, "Powered", value);

            Self::write().update();
        });
    }

    /// new devices show up in devices() while scanning
    pub fn start_scan() {
        adapter_call("StartDiscovery", &[]);
    }

    /// stops looking for devices.
    pub fn stop_scan() {
        adapter_call("StopDiscovery", &[]);
    }

    /// connects the device with this address or name.
    pub fn connect(device: &str) {
        device_call(device, "Connect");
    }

    /// disconnects the device with this address or name.
    pub fn disconnect(device: &str) {
        device_call(device, "Disconnect");
    }

    /// pairs, then connects like other bluetooth menus do; only for devices that pair without a code
    pub fn pair(device: &str) {
        device_calls(device, &["Pair", "Connect"]);
    }

    /// unpairs and removes the device, it comes back only after a new scan
    pub fn forget(device: &str) {
        let Some(path) = resolve(device) else {
            return;
        };

        let path = Argument::Path(path);

        adapter_call("RemoveDevice", &[path]);
    }
}

// accepts the device's address, name, or its d-bus object path
fn resolve(device: &str) -> Option<String> {
    let query = device.trim();

    if is_object_path(query) {
        return Some(String::from(query));
    }

    let devices = Bluetooth::read().devices.clone();

    find_device(&devices, query)
}

fn find_device(devices: &[BluetoothDevice], query: &str) -> Option<String> {
    devices
        .iter()
        .find(|device| {
            device.address.eq_ignore_ascii_case(query) || device.name.eq_ignore_ascii_case(query)
        })
        .map(|device| device.path.clone())
}

fn is_object_path(path: &str) -> bool {
    let mut characters = path.chars();

    characters.next() == Some('/')
        && (path == "/" || !path.ends_with('/'))
        && !path.contains("//")
        && path.chars().all(|character| {
            character.is_ascii_alphanumeric() || character == '_' || character == '/'
        })
}

// looked up again on each call, so input handlers don't have to read the service
fn adapter() -> Option<String> {
    Bluetooth::read().adapter.clone()
}

fn adapter_call(method: &'static str, arguments: &[Argument]) {
    let Some(adapter) = adapter() else {
        return;
    };

    let arguments = arguments.to_vec();

    thread::spawn(move || {
        Bus::system().call(BLUEZ, &adapter, ADAPTER, method, &arguments);

        Bluetooth::write().update();
    });
}

// connecting can take seconds, so it runs on its own thread and the bar keeps drawing
fn device_call(device: &str, method: &'static str) {
    device_calls(device, &[method]);
}

// one after another, each waiting for the one before, like pairing before connecting
fn device_calls(device: &str, methods: &[&'static str]) {
    let Some(device) = resolve(device) else {
        return;
    };

    let methods = methods.to_vec();

    thread::spawn(move || {
        for method in methods {
            Bus::system().call(BLUEZ, &device, DEVICE, method, &[]);

            Bluetooth::write().update();
        }
    });
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn device(path: &str, name: &str, address: &str) -> BluetoothDevice {
        let properties = Value::Map(BTreeMap::from([
            (String::from("Alias"), Value::Text(String::from(name))),
            (String::from("Address"), Value::Text(String::from(address))),
            (
                String::from("Icon"),
                Value::Text(String::from("audio-headset")),
            ),
            (String::from("Paired"), Value::Bool(true)),
            (String::from("Connected"), Value::Bool(false)),
        ]));

        let interfaces = Value::Map(BTreeMap::from([(String::from(DEVICE), properties)]));

        BluetoothDevice::from_interfaces(path, &interfaces)
    }

    #[test]
    fn device_queries_find_by_address_or_name() {
        let devices = vec![device(
            "/org/bluez/hci0/dev_AA",
            "Headset",
            "AA:BB:CC:DD:EE:FF",
        )];

        assert_eq!(
            find_device(&devices, "aa:bb:cc:dd:ee:ff").as_deref(),
            Some("/org/bluez/hci0/dev_AA")
        );
        assert_eq!(
            find_device(&devices, "headset").as_deref(),
            Some("/org/bluez/hci0/dev_AA")
        );
        assert!(find_device(&devices, "unknown").is_none());
    }

    #[test]
    fn object_paths_are_validated_before_sending() {
        assert!(is_object_path("/org/bluez/hci0/dev_AA"));
        assert!(is_object_path("/"));
        assert!(!is_object_path("AA:BB:CC:DD:EE:FF"));
        assert!(!is_object_path("/org//bluez"));
        assert!(!is_object_path("/org/bluez/"));
    }
}
