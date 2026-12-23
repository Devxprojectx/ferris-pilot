use crate::protocol::{RpcRequest, RpcResponse};
use std::collections::VecDeque;

pub trait Transport {
    fn send(&mut self, request: RpcRequest) -> Result<(), String>;
    fn receive(&mut self) -> Option<RpcResponse>;
}

#[derive(Default)]
pub struct LocalTransport {
    pub outbound: VecDeque<RpcRequest>,
    pub inbound: VecDeque<RpcResponse>,
}

impl Transport for LocalTransport {
    fn send(&mut self, request: RpcRequest) -> Result<(), String> {
        self.outbound.push_back(request);
        Ok(())
    }
    fn receive(&mut self) -> Option<RpcResponse> {
        self.inbound.pop_front()
    }
}
