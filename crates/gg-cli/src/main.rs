use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};
use gg_idle_grid::{GridPolicy, NodeMode, TelemetrySnapshot, evaluate_transition};
use gg_noca_bridge::{AllowedNocaAction, NocaTaskRequest, build_cli_args};
use gg_smooth_bridge::{
    SessionFeedInput, SmoothThemePreset, build_session_feed, render_smooth_toml,
    write_session_feed_atomic,
};
use gg_winopt::{ActionOutcome, SystemRunner, WinOptProfile, run_apply_all, run_cleanup, run_debloat, run_optimize};
use serde_json::json;
use std::fs;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "gg-suite",
    version,
    about = "Standalone Windows 11 gaming optimizer, idle-compute grid, Smooth shell bridge, and NOCA task planner"
)]
struct Cli {
    /// Preview system operations without applying changes.
    #[arg(long, global = true)]
    dry_run: bool,

    /// Emit machine-readable JSON output.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Show workspace modules and versions.
    Status,
    /// Windows 11 debloat, gaming optimization, and session cleanup.
    Winopt {
        #[command(subcommand)]
        action: WinoptAction,
    },
    /// Idle-compute grid state transitions and node policy evaluation.
    Grid {
        #[command(subcommand)]
        action: GridAction,
    },
    /// Smooth v0.7.1 glass shell config and session feed integration.
    Smooth {
        #[command(subcommand)]
        action: SmoothAction,
    },
    /// Safe allowlisted NVIDIA NOCA CLI task planning.
    Noca {
        #[command(subcommand)]
        action: NocaAction,
    },
}

#[derive(Subcommand, Debug)]
enum WinoptAction {
    Debloat,
    Optimize,
    ApplyAll,
    Cleanup,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ModeArg {
    Gaming,
    Cooldown,
    Idle,
    Preempting,
}

impl From<ModeArg> for NodeMode {
    fn from(value: ModeArg) -> Self {
        match value {
            ModeArg::Gaming => Self::GamingActive,
            ModeArg::Cooldown => Self::LockedCooldown,
            ModeArg::Idle => Self::IdleServer,
            ModeArg::Preempting => Self::Preempting,
        }
    }
}

#[derive(Subcommand, Debug)]
enum GridAction {
    /// Evaluate the next safe mode for a PC given current telemetry.
    Eval {
        #[arg(long)]
        current: ModeArg,
        #[arg(long)]
        gpu_temp: f32,
        #[arg(long)]
        cpu_temp: f32,
        #[arg(long)]
        idle_secs: u64,
        #[arg(long, default_value_t = 8192)]
        vram_free_mb: u64,
        #[arg(long)]
        session_active: bool,
    },
}

#[derive(Subcommand, Debug)]
enum SmoothAction {
    /// Render a valid Smooth v0.7.1 config.toml preset.
    RenderConfig {
        #[arg(long)]
        output: Option<PathBuf>,
        #[arg(long, default_value = "ar")]
        lang: String,
        #[arg(long, default_value = "GG Smooth")]
        brand: String,
    },
    /// Atomically write Smooth's external session feed JSON.
    SyncSession {
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        label: String,
        #[arg(long)]
        active: bool,
        #[arg(long)]
        progress: Option<f64>,
    },
}

#[derive(Subcommand, Debug)]
enum NocaAction {
    /// Build an injection-free `noca task start` argv plan.
    Plan {
        #[arg(long)]
        pc: String,
        #[arg(long)]
        task_id: String,
        #[arg(long)]
        action: AllowedNocaAction,
        #[arg(long)]
        no_approval: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Status => {
            let status = json!({
                "suite": "gg-smooth-suite",
                "version": env!("CARGO_PKG_VERSION"),
                "dryRunDefault": true,
                "crates": [
                    { "name": "gg-winopt", "status": "ready" },
                    { "name": "gg-idle-grid", "status": "ready" },
                    { "name": "gg-smooth-bridge", "status": "ready" },
                    { "name": "gg-noca-bridge", "status": "ready" },
                    { "name": "gg-cli", "status": "ready" }
                ]
            });
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&status)?);
            } else {
                println!("gg-smooth-suite v{}", env!("CARGO_PKG_VERSION"));
                println!("Modules: gg-winopt, gg-idle-grid, gg-smooth-bridge, gg-noca-bridge, gg-cli");
            }
        }
        Commands::Winopt { action } => {
            let profile = WinOptProfile::default();
            let runner = SystemRunner::new(cli.dry_run);
            let outcomes = match action {
                WinoptAction::Debloat => run_debloat(&profile, &runner),
                WinoptAction::Optimize => run_optimize(&profile, &runner),
                WinoptAction::ApplyAll => run_apply_all(&profile, &runner),
                WinoptAction::Cleanup => run_cleanup(&profile, &runner),
            };
            print_outcomes(&outcomes, cli.json)?;
        }
        Commands::Grid {
            action:
                GridAction::Eval {
                    current,
                    gpu_temp,
                    cpu_temp,
                    idle_secs,
                    vram_free_mb,
                    session_active,
                },
        } => {
            let policy = GridPolicy::default();
            let telemetry = TelemetrySnapshot {
                gpu_temp_c: gpu_temp,
                cpu_temp_c: cpu_temp,
                vram_free_mb,
                session_active,
                idle_secs,
            };
            let decision = evaluate_transition(current.into(), &telemetry, &policy);
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&decision)?);
            } else {
                println!(
                    "next_mode={:?} gpu_cap={}% accept_workloads={} preempt={} — {}",
                    decision.next_mode,
                    decision.gpu_power_cap_pct,
                    decision.accept_workloads,
                    decision.must_preempt_now,
                    decision.reason
                );
            }
        }
        Commands::Smooth { action } => match action {
            SmoothAction::RenderConfig {
                output,
                lang,
                brand,
            } => {
                let preset = SmoothThemePreset {
                    language: lang,
                    brand_name: brand,
                    ..SmoothThemePreset::default()
                };
                let toml_text = render_smooth_toml(&preset);
                if let Some(path) = output {
                    if let Some(parent) = path.parent()
                        && !parent.as_os_str().is_empty()
                    {
                        fs::create_dir_all(parent)?;
                    }
                    fs::write(&path, &toml_text)?;
                    if cli.json {
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&json!({
                                "written": path.display().to_string(),
                                "bytes": toml_text.len()
                            }))?
                        );
                    } else {
                        println!("Wrote Smooth config to {}", path.display());
                    }
                } else if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({ "toml": toml_text }))?
                    );
                } else {
                    print!("{toml_text}");
                }
            }
            SmoothAction::SyncSession {
                output,
                label,
                active,
                progress,
            } => {
                let input = SessionFeedInput {
                    active,
                    label,
                    progress,
                };
                if !cli.dry_run {
                    write_session_feed_atomic(&output, &input)?;
                }
                let feed = build_session_feed(&input);
                if cli.json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "output": output.display().to_string(),
                            "dryRun": cli.dry_run,
                            "feed": feed
                        }))?
                    );
                } else {
                    let verb = if cli.dry_run { "Planned" } else { "Synced" };
                    println!("{verb} Smooth session feed -> {}", output.display());
                }
            }
        },
        Commands::Noca {
            action:
                NocaAction::Plan {
                    pc,
                    task_id,
                    action,
                    no_approval,
                },
        } => {
            let req = NocaTaskRequest {
                task_id,
                target_pc: pc,
                action,
                require_approval: !no_approval,
                dry_run: cli.dry_run,
            };
            let args = build_cli_args(&req)?;
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "binary": "noca",
                        "args": args,
                        "requireApproval": req.require_approval,
                        "dryRun": req.dry_run
                    }))?
                );
            } else {
                println!("noca {}", args.join(" "));
            }
        }
    }

    Ok(())
}

fn print_outcomes(outcomes: &[ActionOutcome], as_json: bool) -> Result<()> {
    if as_json {
        println!("{}", serde_json::to_string_pretty(outcomes)?);
        return Ok(());
    }
    let ok_count = outcomes.iter().filter(|o| o.success).count();
    for o in outcomes {
        let tag = if o.dry_run {
            "DRY-RUN"
        } else if o.success {
            "OK"
        } else {
            "ERR"
        };
        println!("[{tag}] {} -> {}", o.step, o.detail);
    }
    println!("\nSummary: {ok_count}/{} steps succeeded.", outcomes.len());
    Ok(())
}
