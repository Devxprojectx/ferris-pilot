#[derive(Debug, Clone)]
pub struct Config {
    pub endpoint: String,
    pub session_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubConnection {
    pub endpoint: String,
    pub pairing_code: String,
}

impl GithubConnection {
    pub fn parse(input: &str, pairing_code: Option<&str>) -> Result<Self, String> {
        let mut parts = input.split_whitespace();
        let raw_url = parts.next().ok_or("Codespace URL is required")?;
        let code = pairing_code
            .map(|value| value.trim().to_owned())
            .or_else(|| parts.next().map(str::to_owned))
            .ok_or("8-character pairing code is required")?
            .to_uppercase();
        if !matches!(code.len(), 6 | 8) || !code.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("pairing code must be 6 or 8 letters or digits".into());
        }
        let url = raw_url.trim_end_matches('/');
        let endpoint = if url.starts_with("ws://") || url.starts_with("wss://") {
            if url.ends_with("/ws/client") {
                url.to_owned()
            } else {
                format!("{url}/ws/client")
            }
        } else if let Some(rest) = url.strip_prefix("https://") {
            if rest.ends_with("/ws/client") {
                format!("wss://{rest}")
            } else {
                format!("wss://{rest}/ws/client")
            }
        } else if let Some(rest) = url.strip_prefix("http://") {
            if rest.ends_with("/ws/client") {
                format!("ws://{rest}")
            } else {
                format!("ws://{rest}/ws/client")
            }
        } else {
            return Err("use a forwarded http(s) or ws(s) Codespace URL".into());
        };
        Ok(Self {
            endpoint,
            pairing_code: code,
        })
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            endpoint: "ws://127.0.0.1:8080/ws/client".into(),
            session_id: "client".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GithubConnection;

    #[test]
    fn parses_portal_connection_string() {
        let c = GithubConnection::parse("https://8080-example.dev/ ABCD1234", None).unwrap();
        assert_eq!(c.endpoint, "wss://8080-example.dev/ws/client");
    }

    #[test]
    fn parses_url_and_separate_code() {
        let c = GithubConnection::parse("https://example.dev", Some("abcd1234")).unwrap();
        assert_eq!(c.endpoint, "wss://example.dev/ws/client");
        assert_eq!(c.pairing_code, "ABCD1234");
    }
}
