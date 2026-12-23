#[derive(Debug, Clone)]
pub struct Config {
    pub endpoint: String,
    pub session_id: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            endpoint: "ws://127.0.0.1:8787/ws/client".into(),
            session_id: "client".into(),
        }
    }
}
