//! SF6 Steam Presence — REFramework plugin for Windows x64.
#[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
compile_error!("SF6 Steam Presence requires 64-bit Windows.");

mod bridge;
mod config;
mod game;
mod overlay;
mod profile;
mod sdk;
mod steam;
mod worker;
