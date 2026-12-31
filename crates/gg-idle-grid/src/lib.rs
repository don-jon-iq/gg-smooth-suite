//! State machine and node selection for repurposing idle gaming PCs safely.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeMode {
    GamingActive,
    LockedCooldown,
    IdleServer,
    Preempting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkloadKind {
    LocalAiInference,
    LanGameCache,
    RenderFarm,
    GameServer,
    NocaWorker,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridPolicy {
    pub cooldown_secs: u64,
    pub max_gpu_temp_c: f32,
    pub max_cpu_temp_c: f32,
    pub server_gpu_power_cap_pct: u8,
    pub preempt_deadline_ms: u64,
    pub allowed_workloads: Vec<WorkloadKind>,
}

impl Default for GridPolicy {
    fn default() -> Self {
        Self {
            cooldown_secs: 300,
            max_gpu_temp_c: 75.0,
            max_cpu_temp_c: 80.0,
            server_gpu_power_cap_pct: 65,
            preempt_deadline_ms: 3000,
            allowed_workloads: vec![
                WorkloadKind::LocalAiInference,
                WorkloadKind::LanGameCache,
                WorkloadKind::RenderFarm,
                WorkloadKind::GameServer,
                WorkloadKind::NocaWorker,
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub gpu_temp_c: f32,
    pub cpu_temp_c: f32,
    pub vram_free_mb: u64,
    pub session_active: bool,
    pub idle_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionDecision {
    pub next_mode: NodeMode,
    pub gpu_power_cap_pct: u8,
    pub accept_workloads: bool,
    pub must_preempt_now: bool,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeSummary {
    pub node_id: String,
    pub mode: NodeMode,
    pub gpu_temp_c: f32,
    pub vram_free_mb: u64,
    /// Higher values are reserved for back-row / least-used PCs preferred for idle hosting.
    pub seat_priority: u8,
}

/// Evaluates the next safe operating mode for a single gaming PC.
pub fn evaluate_transition(
    current: NodeMode,
    telemetry: &TelemetrySnapshot,
    policy: &GridPolicy,
) -> TransitionDecision {
    if telemetry.session_active {
        if current == NodeMode::IdleServer {
            return TransitionDecision {
                next_mode: NodeMode::Preempting,
                gpu_power_cap_pct: 100,
                accept_workloads: false,
                must_preempt_now: true,
                reason: format!(
                    "Customer session started; preempt idle workloads within {} ms",
                    policy.preempt_deadline_ms
                ),
            };
        }
        return TransitionDecision {
            next_mode: NodeMode::GamingActive,
            gpu_power_cap_pct: 100,
            accept_workloads: false,
            must_preempt_now: false,
            reason: "Customer session active; 100% resources reserved for gaming".to_string(),
        };
    }

    if telemetry.gpu_temp_c >= policy.max_gpu_temp_c {
        return TransitionDecision {
            next_mode: NodeMode::LockedCooldown,
            gpu_power_cap_pct: policy.server_gpu_power_cap_pct,
            accept_workloads: false,
            must_preempt_now: current == NodeMode::IdleServer,
            reason: format!(
                "Thermal guard triggered: GPU {:.1}C >= {:.1}C",
                telemetry.gpu_temp_c, policy.max_gpu_temp_c
            ),
        };
    }

    if telemetry.cpu_temp_c >= policy.max_cpu_temp_c {
        return TransitionDecision {
            next_mode: NodeMode::LockedCooldown,
            gpu_power_cap_pct: policy.server_gpu_power_cap_pct,
            accept_workloads: false,
            must_preempt_now: current == NodeMode::IdleServer,
            reason: format!(
                "Thermal guard triggered: CPU {:.1}C >= {:.1}C",
                telemetry.cpu_temp_c, policy.max_cpu_temp_c
            ),
        };
    }

    if telemetry.idle_secs >= policy.cooldown_secs {
        return TransitionDecision {
            next_mode: NodeMode::IdleServer,
            gpu_power_cap_pct: policy.server_gpu_power_cap_pct,
            accept_workloads: true,
            must_preempt_now: false,
            reason: format!(
                "Idle for {}s (>= {}s) within thermal limits",
                telemetry.idle_secs, policy.cooldown_secs
            ),
        };
    }

    TransitionDecision {
        next_mode: NodeMode::LockedCooldown,
        gpu_power_cap_pct: 100,
        accept_workloads: false,
        must_preempt_now: false,
        reason: format!(
            "Cooling down: {}s / {}s idle elapsed",
            telemetry.idle_secs, policy.cooldown_secs
        ),
    }
}

/// Selects the best eligible `IdleServer` node meeting minimum VRAM requirements,
/// preferring higher `seat_priority` and then cooler GPU temperature.
pub fn select_best_node<'a>(nodes: &'a [NodeSummary], min_vram_mb: u64) -> Option<&'a NodeSummary> {
    nodes
        .iter()
        .filter(|n| n.mode == NodeMode::IdleServer && n.vram_free_mb >= min_vram_mb)
        .max_by(|a, b| {
            a.seat_priority.cmp(&b.seat_priority).then_with(|| {
                // Lower GPU temperature should sort higher.
                b.gpu_temp_c
                    .partial_cmp(&a.gpu_temp_c)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_cooldown_to_idle_server_when_eligible() {
        let policy = GridPolicy::default();
        let wait = evaluate_transition(
            NodeMode::LockedCooldown,
            &TelemetrySnapshot {
                gpu_temp_c: 55.0,
                cpu_temp_c: 45.0,
                vram_free_mb: 10_000,
                session_active: false,
                idle_secs: 120,
            },
            &policy,
        );
        assert_eq!(wait.next_mode, NodeMode::LockedCooldown);
        assert!(!wait.accept_workloads);

        let ready = evaluate_transition(
            NodeMode::LockedCooldown,
            &TelemetrySnapshot {
                gpu_temp_c: 52.0,
                cpu_temp_c: 42.0,
                vram_free_mb: 10_000,
                session_active: false,
                idle_secs: 300,
            },
            &policy,
        );
        assert_eq!(ready.next_mode, NodeMode::IdleServer);
        assert!(ready.accept_workloads);
        assert_eq!(ready.gpu_power_cap_pct, 65);
    }

    #[test]
    fn preempts_immediately_when_customer_starts_session() {
        let policy = GridPolicy::default();
        let decision = evaluate_transition(
            NodeMode::IdleServer,
            &TelemetrySnapshot {
                gpu_temp_c: 60.0,
                cpu_temp_c: 50.0,
                vram_free_mb: 8_000,
                session_active: true,
                idle_secs: 0,
            },
            &policy,
        );
        assert_eq!(decision.next_mode, NodeMode::Preempting);
        assert!(decision.must_preempt_now);
        assert!(!decision.accept_workloads);
        assert_eq!(decision.gpu_power_cap_pct, 100);
    }

    #[test]
    fn thermal_guard_blocks_and_preempts_hot_nodes() {
        let policy = GridPolicy::default();
        let hot_gpu = evaluate_transition(
            NodeMode::IdleServer,
            &TelemetrySnapshot {
                gpu_temp_c: 76.0,
                cpu_temp_c: 50.0,
                vram_free_mb: 8_000,
                session_active: false,
                idle_secs: 600,
            },
            &policy,
        );
        assert_eq!(hot_gpu.next_mode, NodeMode::LockedCooldown);
        assert!(hot_gpu.must_preempt_now);
        assert!(!hot_gpu.accept_workloads);

        let hot_cpu = evaluate_transition(
            NodeMode::LockedCooldown,
            &TelemetrySnapshot {
                gpu_temp_c: 55.0,
                cpu_temp_c: 82.0,
                vram_free_mb: 8_000,
                session_active: false,
                idle_secs: 600,
            },
            &policy,
        );
        assert_eq!(hot_cpu.next_mode, NodeMode::LockedCooldown);
        assert!(!hot_cpu.accept_workloads);
    }

    #[test]
    fn selects_best_idle_node_by_priority_then_coolest_gpu() {
        let nodes = vec![
            NodeSummary {
                node_id: "pc-01".into(),
                mode: NodeMode::GamingActive,
                gpu_temp_c: 40.0,
                vram_free_mb: 12_000,
                seat_priority: 10,
            },
            NodeSummary {
                node_id: "pc-22".into(),
                mode: NodeMode::IdleServer,
                gpu_temp_c: 61.0,
                vram_free_mb: 12_000,
                seat_priority: 8,
            },
            NodeSummary {
                node_id: "pc-27".into(),
                mode: NodeMode::IdleServer,
                gpu_temp_c: 49.0,
                vram_free_mb: 12_000,
                seat_priority: 8,
            },
            NodeSummary {
                node_id: "pc-25".into(),
                mode: NodeMode::IdleServer,
                gpu_temp_c: 42.0,
                vram_free_mb: 4_000,
                seat_priority: 9,
            },
        ];

        let chosen = select_best_node(&nodes, 8_000).unwrap();
        assert_eq!(chosen.node_id, "pc-27");
        assert!(select_best_node(&nodes, 24_000).is_none());
    }
}
