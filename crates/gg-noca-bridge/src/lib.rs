//! Allowlisted, injection-free argv builder for invoking NVIDIA NOCA tasks.

use anyhow::{Result, bail};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum AllowedNocaAction {
    HealthCheck,
    CaptureScreen,
    CheckGameUpdates,
    RunWinoptDryRun,
    RestartStuckLauncher,
}

impl AllowedNocaAction {
    pub fn as_query(self, target_pc: &str) -> String {
        match self {
            Self::HealthCheck => {
                format!("Run a read-only system health check on {target_pc} and report CPU, GPU, RAM, and disk status.")
            }
            Self::CaptureScreen => {
                format!("Capture the current primary display screenshot on {target_pc} for operator diagnostics.")
            }
            Self::CheckGameUpdates => {
                format!("Check Steam, Riot, and Epic game update dialogs on {target_pc} without changing accounts.")
            }
            Self::RunWinoptDryRun => {
                format!("Run gg-suite --dry-run --json winopt apply-all on {target_pc} and return the summary.")
            }
            Self::RestartStuckLauncher => {
                format!("Inspect the launcher process on {target_pc} and restart it cleanly if unresponsive.")
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NocaTaskRequest {
    pub task_id: String,
    pub target_pc: String,
    pub action: AllowedNocaAction,
    pub require_approval: bool,
    pub dry_run: bool,
}

/// Validates identifiers passed to NOCA (`task_id`, `target_pc`): ASCII alphanumeric, `_`, `-`, 1..=64 bytes.
pub fn validate_identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// Builds an injection-free `noca` CLI argument vector (without executing a shell).
pub fn build_cli_args(req: &NocaTaskRequest) -> Result<Vec<String>> {
    if !validate_identifier(&req.task_id) {
        bail!("Invalid task_id '{}': must match [A-Za-z0-9_-]{{1,64}}", req.task_id);
    }
    if !validate_identifier(&req.target_pc) {
        bail!("Invalid target_pc '{}': must match [A-Za-z0-9_-]{{1,64}}", req.target_pc);
    }

    let mut args = vec![
        "task".to_string(),
        "start".to_string(),
        req.target_pc.clone(),
        "--task-id".to_string(),
        req.task_id.clone(),
        "--query".to_string(),
        req.action.as_query(&req.target_pc),
    ];

    if !req.require_approval {
        args.push("--approve-tools".to_string());
    }
    if req.dry_run {
        args.push("--dry-run".to_string());
    }

    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_safe_argv_for_valid_request() {
        let req = NocaTaskRequest {
            task_id: "check-1".into(),
            target_pc: "pc-14".into(),
            action: AllowedNocaAction::HealthCheck,
            require_approval: true,
            dry_run: true,
        };
        let args = build_cli_args(&req).unwrap();
        assert_eq!(args[0], "task");
        assert_eq!(args[1], "start");
        assert_eq!(args[2], "pc-14");
        assert_eq!(args[3], "--task-id");
        assert_eq!(args[4], "check-1");
        assert_eq!(args[5], "--query");
        assert!(args[6].contains("pc-14"));
        assert!(!args.contains(&"--approve-tools".to_string()));
        assert!(args.contains(&"--dry-run".to_string()));
    }

    #[test]
    fn rejects_shell_injection_identifiers() {
        let bad_pc = NocaTaskRequest {
            task_id: "ok-1".into(),
            target_pc: "pc-14; rm -rf /".into(),
            action: AllowedNocaAction::CaptureScreen,
            require_approval: true,
            dry_run: true,
        };
        assert!(build_cli_args(&bad_pc).is_err());

        let bad_task = NocaTaskRequest {
            task_id: "$(whoami)".into(),
            target_pc: "pc-01".into(),
            action: AllowedNocaAction::HealthCheck,
            require_approval: true,
            dry_run: false,
        };
        assert!(build_cli_args(&bad_task).is_err());
    }
}
