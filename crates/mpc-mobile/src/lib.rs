//! The sampler as an iPad app: the same panel, engine and projects as on a computer, started
//! from the iPad's own entry point. Empty on every other system. See docs/ipad.md.

#[cfg(target_os = "ios")]
mod files;
#[cfg(target_os = "ios")]
mod inputs;
#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "ios")]
mod life;
#[cfg(target_os = "ios")]
mod log_ios;
#[cfg(target_os = "ios")]
mod sound;

#[cfg(target_os = "ios")]
pub use ios::mpc_start;
