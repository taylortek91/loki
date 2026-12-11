use std::time::Duration;

use crate::Value;
use crate::services::worker;

use super::mpris;

/// one open player, like spotify, mpv or a browser tab
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaPlayer {
    // the bus name like org.mpris.MediaPlayer2.spotify, which the controls talk to
    pub(crate) name: String,

    // what the player calls itself, like "Spotify"
    pub(crate) identity: String,

    pub(crate) title: String,
    pub(crate) artist: String,
    pub(crate) art_url: String,

    pub(crate) playing: bool,

    pub(crate) position: Duration,
    pub(crate) length: Duration,
}

impl MediaPlayer {
    pub(crate) fn read(name: &str) -> Self {
        let properties = mpris::properties(name);
        let metadata = properties.get("Metadata");

        Self {
            name: String::from(name),
            identity: mpris::identity(name),

            title: String::from(metadata.get("xesam:title").text()),
            artist: first_artist(metadata.get("xesam:artist")),
            art_url: String::from(metadata.get("mpris:artUrl").text()),

            playing: properties.get("PlaybackStatus").text() == "Playing",

            position: micros(properties.get("Position")),
            length: micros(metadata.get("mpris:length")),
        }
    }

    /// the bus name of the player, like org.mpris.MediaPlayer2.spotify.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// what the player calls itself, like "Spotify".
    pub fn identity(&self) -> &str {
        &self.identity
    }

    /// the title of what plays, empty when nothing does.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// who made it, empty when the player does not say.
    pub fn artist(&self) -> &str {
        &self.artist
    }

    /// usually a file:// or https:// link to the cover
    pub fn art_url(&self) -> &str {
        &self.art_url
    }

    /// whether it is playing rather than paused.
    pub fn playing(&self) -> bool {
        self.playing
    }

    /// how far into the track it is, as of the last update.
    pub fn position(&self) -> Duration {
        self.position
    }

    /// how long the track is, zero when unknown.
    pub fn length(&self) -> Duration {
        self.length
    }

    /// plays it, or pauses it when it is playing.
    pub fn play_pause(&self) {
        self.send("PlayPause");
    }

    /// skips to the next track.
    pub fn next(&self) {
        self.send("Next");
    }

    /// goes back to the previous track.
    pub fn previous(&self) {
        self.send("Previous");
    }

    fn send(&self, method: &'static str) {
        let name = self.name.clone();

        worker::run(move || mpris::send(&name, method));
    }
}

// mpris gives a list of artists, a bar only has room for one
fn first_artist(artists: &Value) -> String {
    let Some(first) = artists.list().first() else {
        return String::new();
    };

    String::from(first.text())
}

// mpris counts time in microseconds, and a missing value reads as 0
fn micros(value: &Value) -> Duration {
    let micros = value.number().max(0.0) as u64;

    Duration::from_micros(micros)
}
