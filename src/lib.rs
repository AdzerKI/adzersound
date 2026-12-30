#[cfg(windows)]
pub mod capture;
pub mod census;
#[cfg(windows)]
pub mod discovery;
#[cfg(windows)]
pub mod endpoint;
#[cfg(windows)]
pub mod engine;
pub mod flac;
pub mod format;
pub mod hum;
pub mod lag;
pub mod palette;
pub mod parameters;
#[cfg(windows)]
pub mod prompt;
pub mod receivers;
#[cfg(windows)]
pub mod route;
#[cfg(windows)]
pub mod settings;
#[cfg(windows)]
pub mod setup;
pub mod spectrum;
pub mod stream;
pub mod tape;
pub mod text;
#[cfg(windows)]
pub mod tray;
pub mod upnp;
#[cfg(windows)]
pub mod urgent;
#[cfg(windows)]
pub mod window;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
