#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TargetLock {
    target: Option<String>,
}

impl TargetLock {
    pub fn acquire(&mut self, target: impl Into<String>) -> bool {
        if self.target.is_some() {
            return false;
        }
        self.target = Some(target.into());
        true
    }
    pub fn release(&mut self) {
        self.target = None;
    }
    pub fn owns(&self, target: &str) -> bool {
        self.target.as_deref() == Some(target)
    }
}
