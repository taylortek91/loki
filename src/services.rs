mod apps;
#[cfg(feature = "audio")]
mod audio;
mod battery;
#[cfg(feature = "dbus")]
mod bluetooth;
#[cfg(feature = "dbus")]
mod brightness;
mod clipboard;
mod cpu;
#[cfg(feature = "lock")]
mod lock;
#[cfg(feature = "dbus")]
mod media;
mod memory;
#[cfg(feature = "dbus")]
mod network;
#[cfg(feature = "dbus")]
mod notifications;
mod palette;
#[cfg(feature = "lock")]
mod pam;
pub mod store;
mod worker;
mod workspace;
mod workspaces;
mod write;

use std::any::TypeId;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::sync::{PoisonError, RwLockReadGuard};
use std::thread;
use std::time::Duration;

use crate::changes;

pub use apps::{Apps, DesktopApp};
#[cfg(feature = "audio")]
pub use audio::{Audio, AudioApp};
pub use battery::Battery;
#[cfg(feature = "dbus")]
pub use bluetooth::{Bluetooth, BluetoothDevice};
#[cfg(feature = "dbus")]
pub use brightness::Brightness;
pub use clipboard::Clipboard;
pub use cpu::Cpu;
#[cfg(feature = "lock")]
pub use lock::Lock;
#[cfg(feature = "dbus")]
pub use media::{Media, MediaPlayer};
pub use memory::Memory;
#[cfg(feature = "dbus")]
pub use network::{AccessPoint, Link, Network};
#[cfg(feature = "dbus")]
pub use notifications::{Action, Notification, Notifications, Urgency};
pub use palette::Palette;
#[cfg(feature = "lock")]
pub use pam::{Pam, PamConfig, PamError, PamMessage, PamMessageKind, PamResult};
pub use workspace::Workspace;
pub use workspaces::Workspaces;
pub use write::Write;

// what a thread holds of one service right now
#[derive(Default, Clone, Copy)]
struct Held {
    reads: usize,
    write: bool,
}

thread_local! {
    /*
     * the service locks this thread holds, by type. a lock waits on itself
     * only within one thread, so this is where a deadlock can be seen
     * before it hangs: taking a write while reading, or reading while writing
     */
    static HELD: RefCell<HashMap<TypeId, Held>> = RefCell::new(HashMap::new());
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Read,
    Write,
}

// stops with a clear message when the lock asked for waits on this same thread
fn check<S: 'static>(kind: Kind) {
    let held = HELD.with_borrow(|held| held.get(&TypeId::of::<S>()).copied().unwrap_or_default());

    let clash = match kind {
        Kind::Read => held.write,
        Kind::Write => held.write || held.reads > 0,
    };

    if !clash {
        return;
    }

    let name = std::any::type_name::<S>();

    match kind {
        Kind::Read => panic!(
            "{name} is being written on this thread, reading it now would wait forever: drop the write first"
        ),
        Kind::Write => panic!(
            "{name} is being read on this thread, writing it now would wait forever: drop the read first"
        ),
    }
}

fn acquire<S: 'static>(kind: Kind) {
    HELD.with_borrow_mut(|held| {
        let entry = held.entry(TypeId::of::<S>()).or_default();

        match kind {
            Kind::Read => entry.reads += 1,
            Kind::Write => entry.write = true,
        }
    });
}

fn release<S: 'static>(kind: Kind) {
    HELD.with_borrow_mut(|held| {
        let Some(entry) = held.get_mut(&TypeId::of::<S>()) else {
            return;
        };

        match kind {
            Kind::Read => entry.reads = entry.reads.saturating_sub(1),
            Kind::Write => entry.write = false,
        }

        if entry.reads == 0 && !entry.write {
            held.remove(&TypeId::of::<S>());
        }
    });
}

/*
 * a read guard that knows it is held: it reads like the lock itself did,
 * and a write of the same service on this thread stops with a message
 * instead of hanging, which the plain guard would never explain
 */
pub struct Read<S: 'static> {
    guard: RwLockReadGuard<'static, S>,
}

impl<S> Deref for Read<S> {
    type Target = S;

    fn deref(&self) -> &S {
        &self.guard
    }
}

impl<S: 'static> Drop for Read<S> {
    fn drop(&mut self) {
        release::<S>(Kind::Read);
    }
}

/// a piece of shell state shared by every window, kept in one place and read by type.
///
/// Implement it on a type, and `Type::read()` and `Type::write()` reach the one copy
/// every window shares; a change wakes the windows that read it.
pub trait Service: Send + Sync + Sized + 'static {
    /// the value it starts as, made the first time it is used.
    fn new() -> Self;

    /// how often `listen` checks it again, a second by default.
    fn interval() -> Duration {
        Duration::from_secs(1)
    }

    /// reads the source again and says whether anything a window shows changed
    fn update(&mut self) -> bool {
        false
    }

    /*
     * runs on the service's own thread, so waiting here never
     * freezes drawing; event-driven services replace it with their
     * own loop, and services that only change through input with
     * an empty one
     */
    /// runs on its own thread, see the docs above.
    fn listen() {
        loop {
            thread::sleep(Self::interval());

            let mut service = Self::write();

            // a poll that found nothing new redraws nothing
            if !service.update() {
                service.quiet();
            }
        }
    }

    /// the shared value, for looking at. it remembers the read, so a later change redraws
    /// only the windows that read it.
    fn read() -> Read<Self> {
        check::<Self>(Kind::Read);

        // remembered, so a later change redraws only the windows that read it
        changes::note_read(TypeId::of::<Self>());

        let guard = store::find::<Self>()
            .read()
            .unwrap_or_else(PoisonError::into_inner);

        acquire::<Self>(Kind::Read);

        Read { guard }
    }

    /*
     * for input handlers: inside view() a read of the same service is
     * still held, so this would wait forever, and says so instead
     */
    /// the shared value, for changing. dropping it tells the windows that read it.
    ///
    /// for input handlers: inside a view a read of the same service is still held,
    /// so this would wait forever, and says so instead.
    fn write() -> Write<Self> {
        check::<Self>(Kind::Write);

        let guard = store::find::<Self>()
            .write()
            .unwrap_or_else(PoisonError::into_inner);

        acquire::<Self>(Kind::Write);

        Write {
            guard,
            quiet: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[derive(Default)]
    struct Counter(u32);

    impl Service for Counter {
        fn new() -> Self {
            Self::default()
        }

        fn listen() {}
    }

    // the two services below are only for the deadlock tests, each test its own
    #[derive(Default)]
    struct ReadThenWrite(u32);

    impl Service for ReadThenWrite {
        fn new() -> Self {
            Self::default()
        }

        fn listen() {}
    }

    #[derive(Default)]
    struct WriteThenRead(u32);

    impl Service for WriteThenRead {
        fn new() -> Self {
            Self::default()
        }

        fn listen() {}
    }

    #[test]
    fn writing_while_reading_panics_instead_of_hanging() {
        let read = ReadThenWrite::read();

        let caught = std::panic::catch_unwind(|| {
            let _write = ReadThenWrite::write();
        });

        assert!(
            caught.is_err(),
            "a write under a read of the same thread has to stop"
        );

        drop(read);

        // the lock was never taken, so the service still works after
        assert_eq!(ReadThenWrite::read().0, 0);
    }

    #[test]
    fn reading_while_writing_panics_instead_of_hanging() {
        let write = WriteThenRead::write();

        let caught = std::panic::catch_unwind(|| {
            let _read = WriteThenRead::read();
        });

        assert!(
            caught.is_err(),
            "a read under a write of the same thread has to stop"
        );

        drop(write);

        assert_eq!(WriteThenRead::read().0, 0);
    }

    #[test]
    fn reads_after_a_write_panicked() {
        let failed = thread::spawn(|| {
            let _counter = Counter::write();

            panic!("a write that fails halfway");
        });

        assert!(failed.join().is_err());

        assert_eq!(Counter::read().0, 0);
    }
}
