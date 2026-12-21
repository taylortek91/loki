use smithay_client_toolkit::reexports::calloop::{LoopHandle, ping::make_ping};

use crate::changes;

use super::WaylandState;

pub fn insert(handle: &LoopHandle<'static, WaylandState>) {
    let (ping, source) = make_ping().expect("failed to create wake ping");

    handle
        .insert_source(source, |_, _, state| {
            #[cfg(feature = "lock")]
            {
                state.end_lock_if_unlocked();

                state.start_lock_if_asked();
            }

            state.open_requested();

            state.close_requested();

            state.paste_if_asked();

            state.process_dropped();

            state.request_changed_frames();
        })
        .expect("failed to insert wake ping");

    changes::set_waker(move || ping.ping());

    // changes, windows and pastes requested while the app was starting had no
    // waker yet; one ping makes the first dispatch process them
    changes::mark_all();
}
