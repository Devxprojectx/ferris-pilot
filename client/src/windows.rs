#[cfg(windows)]
pub fn native_status() -> &'static str {
    "Windows integration boundary enabled"
}
#[cfg(not(windows))]
pub fn native_status() -> &'static str {
    "Windows integration unavailable on this platform"
}
#[cfg(windows)]
pub fn capture_status() -> &'static str {
    "Screen capture hook enabled"
}
#[cfg(not(windows))]
pub fn capture_status() -> &'static str {
    "Screen capture unsupported on Linux (Windows-only hook)"
}
#[cfg(windows)]
pub fn floating_pill() -> String {
    "Floating pill hook enabled".into()
}
#[cfg(not(windows))]
pub fn floating_pill() -> String {
    "Floating pill unsupported on Linux (Windows-only hook)".into()
}
#[cfg(windows)]
pub fn connect_roblox_mcp() -> String {
    "Roblox Studio MCP discovery enabled".into()
}
#[cfg(not(windows))]
pub fn connect_roblox_mcp() -> String {
    "Roblox Studio MCP unsupported on Linux (Windows-only stdio hook)".into()
}
