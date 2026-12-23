#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolAction {
    Proposed(String),
    Confirmed(String),
}

#[derive(Default)]
pub struct ToolExecutor;

impl ToolExecutor {
    pub fn propose(&self, tool: &str) -> ToolAction {
        ToolAction::Proposed(tool.to_owned())
    }
    pub fn confirm(&self, action: ToolAction, approved: bool) -> Result<ToolAction, String> {
        match (action, approved) {
            (ToolAction::Proposed(tool), true) => Ok(ToolAction::Confirmed(tool)),
            (_, false) => Err("tool action was not approved".into()),
            (ToolAction::Confirmed(_), true) => Err("tool action already confirmed".into()),
        }
    }
}
