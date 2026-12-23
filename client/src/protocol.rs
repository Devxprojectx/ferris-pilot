use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcRequest {
    pub jsonrpc: String,
    pub id: u64,
    pub method: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcResponse {
    pub jsonrpc: String,
    pub id: Option<u64>,
    pub result: Option<serde_json::Value>,
    pub error: Option<serde_json::Value>,
}

pub fn request(id: u64, method: impl Into<String>, params: serde_json::Value) -> RpcRequest {
    RpcRequest {
        jsonrpc: "2.0".into(),
        id,
        method: method.into(),
        params,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn emits_json_rpc_two() {
        assert_eq!(
            request(1, "health.get", serde_json::json!({})).jsonrpc,
            "2.0"
        );
    }
}
