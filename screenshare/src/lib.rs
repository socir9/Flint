//! ScreenShare's authenticated transport and signed update protocol.
extern crate self as screenshare;
pub mod diagnostics;
pub mod profile_images;
pub mod media_types;
pub mod network;
pub mod process;
pub mod rtc;
pub mod gpu_encoder;
pub mod microphone;
pub mod audio_processing;
mod microphone_processing;

pub mod media_join;
pub mod media_stats;
pub mod video_policy;
pub mod web_links;

pub mod audio_devices;

pub mod capture_sources;

pub mod screen_audio;
pub mod audio_playback;
#[cfg(target_os = "linux")]
pub mod wayland_direct;

pub mod playout_route;

pub mod thumbnail;
