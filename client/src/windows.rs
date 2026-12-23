#[cfg(windows)]
pub fn native_status() -> &'static str {
    "Windows integration boundary enabled"
}

#[cfg(not(windows))]
pub fn native_status() -> &'static str {
    "Windows integration unavailable on this platform"
}
