mod mpris;
mod player;

use std::thread;
use std::time::Duration;

use crate::Service;
use crate::services::worker;

pub use player::MediaPlayer;

#[derive(Default)]
/// what the players are playing, following whichever is active.
pub struct Media {
    players: Vec<MediaPlayer>,

    // the player the single-player methods show and control
    active: Option<usize>,
}

/*
 * polled, because players don't announce the position while a track
 * plays; play, pause and new tracks are announced, so those show at once
 */
impl Service for Media {
    fn new() -> Self {
        // start empty; the listener fills it without blocking a frame
        Self::default()
    }

    // a paused player reads the same every poll; a playing one moves its position
    fn update(&mut self) -> bool {
        let before = self.active().map(|player| player.name.clone());

        let fresh = Self::fetch(before.as_deref());

        if fresh.players == self.players && fresh.active == self.active {
            return false;
        }

        *self = fresh;

        true
    }

    fn listen() {
        thread::spawn(|| {
            for _ in mpris::changes() {
                refresh();
            }
        });

        loop {
            refresh();

            thread::sleep(Self::interval());
        }
    }
}

impl Media {
    // asks the players with no lock held
    fn fetch(before: Option<&str>) -> Self {
        let mut players = Vec::new();

        for name in mpris::names() {
            players.push(MediaPlayer::read(&name));
        }

        let mut fresh = Self {
            players,
            active: None,
        };

        fresh.active = fresh.choose_active(before);

        fresh
    }
}

// a read that found nothing new redraws nothing
fn refresh() {
    let before = Media::read().active().map(|player| player.name.clone());

    let fresh = Media::fetch(before.as_deref());

    let mut media = Media::write();

    if fresh.players == media.players && fresh.active == media.active {
        media.quiet();
    } else {
        *media = fresh;
    }
}

impl Media {
    /// every open player, in the same order on every poll
    pub fn players(&self) -> &[MediaPlayer] {
        &self.players
    }

    /// the one playing, or the one shown last, or the first; none when no player is open.
    pub fn active(&self) -> Option<&MediaPlayer> {
        self.players.get(self.active?)
    }

    /// empty when no player is open
    pub fn title(&self) -> &str {
        self.active().map_or("", MediaPlayer::title)
    }

    /// who made what plays, empty when the player does not say.
    pub fn artist(&self) -> &str {
        self.active().map_or("", MediaPlayer::artist)
    }

    /// usually a file:// or https:// link to the cover
    pub fn art_url(&self) -> &str {
        self.active().map_or("", MediaPlayer::art_url)
    }

    /// whether it is playing rather than paused.
    pub fn playing(&self) -> bool {
        self.active().is_some_and(MediaPlayer::playing)
    }

    /// how far into the track it is, as of the last update.
    pub fn position(&self) -> Duration {
        self.active().map_or(Duration::ZERO, MediaPlayer::position)
    }

    /// how long the track is, zero when unknown.
    pub fn length(&self) -> Duration {
        self.active().map_or(Duration::ZERO, MediaPlayer::length)
    }

    /// plays it, or pauses it when it is playing.
    pub fn play_pause() {
        send_to_active("PlayPause");
    }

    /// skips to the next track.
    pub fn next() {
        send_to_active("Next");
    }

    /// goes back to the previous track.
    pub fn previous() {
        send_to_active("Previous");
    }

    // a paused player stays active, so pausing doesn't make the bar jump to another one
    fn choose_active(&self, before: Option<&str>) -> Option<usize> {
        if let Some(playing) = self.players.iter().position(MediaPlayer::playing) {
            return Some(playing);
        }

        if let Some(before) = before
            && let Some(kept) = self.players.iter().position(|player| player.name == before)
        {
            return Some(kept);
        }

        if self.players.is_empty() {
            return None;
        }

        Some(0)
    }
}

fn send_to_active(method: &'static str) {
    worker::run(move || {
        // the name is copied out, so the lock is let go before waiting on the player
        let name = Media::read().active().map(|player| player.name.clone());

        // with no player open there is nothing to control
        let Some(name) = name else {
            return;
        };

        mpris::send(&name, method);
    });
}
