//! Windows provider: kernel32 (topology), PDH (memory per node) and ntdll (use per CPU).

#[cfg(windows)]
mod api;
pub mod parse;
#[cfg(windows)]
mod programs;

#[cfg(windows)]
pub use api::WindowsProvider;
#[cfg(windows)]
pub use programs::scan;
