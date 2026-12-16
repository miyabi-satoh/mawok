// Modified by Longbridge for gpui-fast.
#![cfg(any(target_os = "linux", target_os = "freebsd"))]
mod fast;
mod linux;

pub use linux::{current_platform, linux_platform};
// mawok spike patch: pass an xdg-activation token received while running
#[cfg(feature = "wayland")]
pub use linux::set_pending_activation_token;
