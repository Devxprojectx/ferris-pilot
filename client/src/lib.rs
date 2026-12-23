pub mod target_lock;
pub mod tools;

#[cfg(test)]
mod tests {
    use crate::target_lock::TargetLock;
    use crate::tools::{ToolAction, ToolExecutor};

    #[test]
    fn target_lock_is_exclusive() {
        let mut lock = TargetLock::default();
        assert!(lock.acquire("desktop"));
        assert!(!lock.acquire("other"));
        assert!(lock.owns("desktop"));
    }

    #[test]
    fn tools_require_confirmation() {
        let executor = ToolExecutor;
        let proposal = executor.propose("open");
        assert_eq!(
            executor.confirm(proposal, false),
            Err("tool action was not approved".into())
        );
        assert_eq!(
            executor.confirm(ToolAction::Proposed("open".into()), true),
            Ok(ToolAction::Confirmed("open".into()))
        );
    }
}
