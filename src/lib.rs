#![warn(missing_docs)]
#![cfg_attr(feature = "testing", allow(missing_docs))]

//! a library for building Wayland desktop shells: bars, panels, launchers and
//! lock screens, written as plain Rust and run by the `amane` command.

#[cfg(target_env = "gnu")] // skip glibc tuning if there is no glibc
mod allocator;
mod animation;
mod app;
mod cache;
mod changes;
mod compositor;
#[cfg(feature = "dbus")]
mod dbus;
mod files;
mod frame;
mod full;
mod graphics;
mod icons;
mod input;
mod ipc;
mod layer_window;
mod macros;
mod monitor;
mod placement;
mod process;
mod scale;
mod services;
mod state;
mod style;
mod timing;
mod wayland;
mod widgets;
mod window;

#[cfg(feature = "testing")]
pub mod testing;

pub use animation::{Animation, Blend, Easing, request_frame};
pub use app::App;
#[cfg(feature = "dbus")]
pub use dbus::{Argument, Bus, Method, Signal, Value};
pub use files::watch_file;
pub use full::Full;
pub use graphics::{Cap, Color, Gradient, Weight};
pub use icons::Icons;
pub use input::cursor_names::{
    Crosshair, Default, Grab, Grabbing, Move, NotAllowed, Pointer, ResizeBottom, ResizeBottomLeft,
    ResizeBottomRight, ResizeHorizontal, ResizeLeft, ResizeRight, ResizeTop, ResizeTopLeft,
    ResizeTopRight, ResizeVertical, Text, Wait,
};
pub use input::{Button, Cursor, Drag, Key, Point, Scroll};
pub use ipc::{IpcCall, ipc_socket};
pub use layer_window::{
    BackgroundBlur, Horizontal, InputArea, Keyboard, Layer, LayerWindow, Margin, Vertical,
    WindowSize, Zone,
};
pub use monitor::Monitor;
pub use placement::{Align, Center, End, Justify, Padding, Size, Start};
pub use process::{lines, output, spawn};
#[cfg(feature = "dbus")]
pub use services::{
    AccessPoint, Action, Bluetooth, BluetoothDevice, Brightness, Link, Media, MediaPlayer, Network,
    Notification, Notifications, Urgency,
};
pub use services::{
    Apps, Battery, Clipboard, Cpu, DesktopApp, Memory, Palette, Service, Workspace, Workspaces,
};
#[cfg(feature = "audio")]
pub use services::{Audio, AudioApp};
#[cfg(feature = "lock")]
pub use services::{Lock, Pam, PamConfig, PamError, PamMessage, PamMessageKind, PamResult};
pub use style::{Edge, Edges, Fill, Image, Mask, Radius, Shadow};
pub use widgets::{
    Arc, Canvas, Circle, Column, Icon, Line, Menu, MenuEvent, MenuItem, Path, Popup, Rectangle,
    Row, ScrollArea, Shape, Stack, Text, TextInput, Tooltip, Widget,
};

pub use placement::Justify::{SpaceAround, SpaceBetween, SpaceEvenly};
pub use placement::Size::Parent;
pub use state::{Scope, State};
pub use window::{Window, close_window, open_popup, open_window, window_size};
