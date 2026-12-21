//! HiVE Station core library (`hive-core`).
//!
//! Offline-first Rust engine providing strict `%LOCALAPPDATA%\HiVE Station\` runtime isolation,
//! deterministic source/binary security auditing, Win32 Authenticode inspection, SHA-256 pinning,
//! bidirectional port settings synchronization, and safe shared save vault management.

pub mod community;
pub mod config;
pub mod diagnostics;
pub mod game_verify;
pub mod hardware;
pub mod keybinds;
pub mod launch_options;
pub mod migration;
pub mod mods;
pub mod multiplayer;
pub mod nvprofile;
pub mod paths;
pub mod ports;
pub mod presets;
pub mod runner;
pub mod saves;
pub mod sdk;
pub mod security;
pub mod toolchain;
pub mod updater;

pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_NAME: &str = "HiVE Station";
