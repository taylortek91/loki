mod image_hint;
mod notification;
mod server;

pub use notification::{Action, Notification, Urgency};

use crate::Service;

// keep a flooding program from growing the list without bound
const MAX_NOTIFICATIONS: usize = 500;

/// the notifications on screen, and the daemon that takes them from other programs.
pub struct Notifications {
    list: Vec<Notification>,

    // the spec keeps 0 for "no notification", so ids start at 1
    next_id: u32,

    running: bool,
}

// the numbers the spec gives each way a notification can close
#[derive(Clone, Copy)]
pub enum Reason {
    Dismissed = 2,

    // the sender asked with CloseNotification
    Closed = 3,
}

/*
 * loki is the notification server here: programs send
 * their notifications to it, instead of loki asking anyone
 */
impl Service for Notifications {
    fn new() -> Self {
        Self {
            list: Vec::new(),
            next_id: 1,
            running: false,
        }
    }

    fn listen() {
        server::run();
    }
}

impl Notifications {
    /// oldest first
    pub fn list(&self) -> &[Notification] {
        &self.list
    }

    /// false when another daemon like mako or dunst already owns the name
    pub fn running(&self) -> bool {
        self.running
    }

    /// closes the notification with this id.
    pub fn dismiss(id: u32) {
        let closed = {
            let mut notifications = Self::write();

            notifications.close(id)
        };

        if closed {
            server::announce_closed(id, Reason::Dismissed);
        }
    }

    /// closes every notification.
    pub fn clear() {
        let closed = {
            let mut notifications = Self::write();

            let ids: Vec<u32> = notifications
                .list
                .iter()
                .map(|notification| notification.id)
                .collect();

            let mut closed = Vec::new();

            for id in ids {
                if notifications.close(id) {
                    closed.push(id);
                }
            }

            closed
        };

        for id in closed {
            server::announce_closed(id, Reason::Dismissed);
        }
    }

    /// a button was pressed, pass the key from notification.actions()
    pub fn invoke(id: u32, key: &str) {
        let (found, closed) = {
            let mut notifications = Self::write();

            notifications.run_action(id)
        };

        if found {
            server::announce_action(id, key);

            if closed {
                server::announce_closed(id, Reason::Dismissed);
            }
        }
    }

    /// the notification itself was clicked: its default action, or a dismiss when it has none
    pub fn click(id: u32) {
        let has_default = {
            let notifications = Self::read();

            notifications
                .list
                .iter()
                .any(|notification| notification.id == id && notification.has_default)
        };

        if has_default {
            Self::invoke(id, server::DEFAULT_ACTION);
            return;
        }

        let closed = {
            let mut notifications = Self::write();

            notifications.close(id)
        };

        if closed {
            server::announce_closed(id, Reason::Dismissed);
        }
    }

    // the spec closes a notification once an action ran, unless it asked to stay
    fn run_action(&mut self, id: u32) -> (bool, bool) {
        let Some(notification) = self.list.iter().find(|notification| notification.id == id) else {
            return (false, false);
        };

        let resident = notification.resident;

        if resident {
            return (true, false);
        }

        (true, self.close(id))
    }

    // a sender may replace its own earlier notification, which keeps its id and place
    fn add(&mut self, mut notification: Notification, replaces_id: u32) -> u32 {
        let replaced = self.list.iter_mut().find(|old| old.id == replaces_id);

        if let Some(old) = replaced {
            notification.id = replaces_id;

            image_hint::remove(&old.image);

            *old = notification;

            return replaces_id;
        }

        // a sender flooding notifications must not grow memory or saved images forever
        if self.list.len() >= MAX_NOTIFICATIONS
            && let Some(oldest) = self.list.first()
        {
            image_hint::remove(&oldest.image);
        }

        if self.list.len() >= MAX_NOTIFICATIONS {
            self.list.remove(0);
        }

        let id = self.next_id;

        self.next_id += 1;

        notification.id = id;

        self.list.push(notification);

        id
    }

    fn close(&mut self, id: u32) -> bool {
        let Some(index) = self
            .list
            .iter()
            .position(|notification| notification.id == id)
        else {
            return false;
        };

        let closed = self.list.remove(index);

        image_hint::remove(&closed.image);

        true
    }
}
