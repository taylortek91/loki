mod app;
mod pulse;

pub use app::AudioApp;

use crate::Service;
use crate::services::worker;

use pulse::Device;

#[derive(Default, PartialEq)]
/// the sound in and out, and the programs playing.
pub struct Audio {
    // 0 to 100, for the default output
    volume: u8,

    muted: bool,

    // 0 to 100, for the default microphone
    microphone_volume: u8,

    microphone_muted: bool,

    // the apps playing sound right now
    apps: Vec<AudioApp>,
}

// event-driven, the sound server announces every volume change
impl Service for Audio {
    fn new() -> Self {
        // start empty; the listener fills it without blocking a frame
        Self::default()
    }

    fn update(&mut self) -> bool {
        let fresh = Self::fetch();

        if fresh == *self {
            return false;
        }

        *self = fresh;

        true
    }

    // the sound server also announces changes to devices nothing shows
    fn listen() {
        pulse::watch(|| {
            // pulse is asked with no write lock held
            let fresh = Audio::fetch();

            let mut audio = Audio::write();

            if fresh == *audio {
                audio.quiet();
            } else {
                *audio = fresh;
            }
        });
    }
}

impl Audio {
    // reads the sound server with no lock held
    fn fetch() -> Self {
        let output = pulse::read(Device::Output);
        let input = pulse::read(Device::Input);

        Self {
            volume: output.volume,
            muted: output.muted,
            microphone_volume: input.volume,
            microphone_muted: input.muted,
            apps: app::group(&pulse::streams()),
        }
    }
}

impl Audio {
    /// how loud the output is, from 0 to 100.
    pub fn volume(&self) -> u8 {
        self.volume
    }

    /// whether the output is muted.
    pub fn muted(&self) -> bool {
        self.muted
    }

    /// how loud the input is, from 0 to 100.
    pub fn microphone_volume(&self) -> u8 {
        self.microphone_volume
    }

    /// whether the input is muted.
    pub fn microphone_muted(&self) -> bool {
        self.microphone_muted
    }

    /// the programs making sound right now.
    pub fn apps(&self) -> &[AudioApp] {
        &self.apps
    }

    /// anything above 100 is treated as 100
    pub fn set_volume(volume: u8) {
        worker::run(move || pulse::set_volume(Device::Output, volume.min(100)));
    }

    /// mutes the output, or unmutes it.
    pub fn toggle_mute() {
        worker::run(|| toggle(Device::Output));
    }

    /// anything above 100 is treated as 100
    pub fn set_microphone_volume(volume: u8) {
        worker::run(move || pulse::set_volume(Device::Input, volume.min(100)));
    }

    /// mutes the input, or unmutes it.
    pub fn toggle_microphone_mute() {
        worker::run(|| toggle(Device::Input));
    }

    /// every stream the app plays gets the level; anything above 100 is treated as 100
    pub fn set_app_volume(app: &AudioApp, volume: u8) {
        let app = app.clone();

        worker::run(move || {
            for stream in app_streams(&app) {
                pulse::set_stream_volume(&stream, volume.min(100));
            }
        });
    }

    /// mutes all of the app's streams, or unmutes them once they all are
    pub fn toggle_app_mute(app: &AudioApp) {
        let app = app.clone();

        worker::run(move || {
            let streams = app_streams(&app);

            let muted = streams.iter().all(|stream| stream.muted);

            for stream in &streams {
                pulse::set_stream_muted(stream, !muted);
            }
        });
    }
}

fn app_streams(app: &AudioApp) -> Vec<pulse::Stream> {
    let mut streams = pulse::streams();

    streams.retain(|stream| app.plays(stream));

    streams
}

fn toggle(device: Device) {
    let level = pulse::read(device);

    pulse::set_muted(device, !level.muted);
}
