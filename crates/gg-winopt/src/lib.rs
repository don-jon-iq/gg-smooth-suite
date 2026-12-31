//! Safe Windows 11 debloating, gaming performance optimization, and session cleanup.

use anyhow::{Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[cfg(windows)]
use std::process::Command;

/// Complete Windows 11 gaming optimization profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WinOptProfile {
    pub profile_name: String,
    pub backup_dir: String,
    pub remove_provisioned: bool,
    pub remove_onedrive: bool,
    pub bloatware_packages: Vec<String>,
    pub ultimate_performance_power: bool,
    pub gaming_registry_tweaks: bool,
    pub disable_telemetry_and_ui_bloat: bool,
    pub disable_game_dvr: bool,
    pub disable_services: Vec<String>,
    pub cleanup_processes: Vec<String>,
    pub clear_temp_dirs: bool,
    pub clear_browser_sessions: bool,
}

impl Default for WinOptProfile {
    fn default() -> Self {
        Self {
            profile_name: "win11-gaming-clean".to_string(),
            backup_dir: r"C:\ProgramData\GGSmoothSuite\backups".to_string(),
            remove_provisioned: true,
            remove_onedrive: true,
            bloatware_packages: vec![
                "Microsoft.BingNews".into(),
                "Microsoft.BingWeather".into(),
                "Microsoft.BingSearch".into(),
                "Microsoft.MicrosoftSolitaireCollection".into(),
                "Clipchamp.Clipchamp".into(),
                "Microsoft.Copilot".into(),
                "MicrosoftTeams".into(),
                "MSTeams".into(),
                "Microsoft.Todos".into(),
                "Microsoft.WindowsFeedbackHub".into(),
                "Microsoft.People".into(),
                "Microsoft.GetHelp".into(),
                "Microsoft.Getstarted".into(),
                "Microsoft.WindowsAlarms".into(),
                "Microsoft.WindowsMaps".into(),
                "Microsoft.ZuneMusic".into(),
                "Microsoft.ZuneVideo".into(),
                "Microsoft.OutlookForWindows".into(),
                "Microsoft.PowerAutomateDesktop".into(),
                "Microsoft.DevHome".into(),
                "Microsoft.YourPhone".into(),
                "MicrosoftCorporationII.QuickAssist".into(),
                "Microsoft.549981C3F5F10".into(),
            ],
            ultimate_performance_power: true,
            gaming_registry_tweaks: true,
            disable_telemetry_and_ui_bloat: true,
            disable_game_dvr: true,
            disable_services: vec![
                "DiagTrack".into(),
                "dmwappushservice".into(),
                "MapsBroker".into(),
                "RetailDemo".into(),
                "WerSvc".into(),
                "Fax".into(),
                "RemoteRegistry".into(),
                "SysMain".into(),
            ],
            cleanup_processes: vec![
                "chrome.exe".into(),
                "msedge.exe".into(),
                "Discord.exe".into(),
                "steamwebhelper.exe".into(),
                "RiotClientServices.exe".into(),
                "EpicGamesLauncher.exe".into(),
            ],
            clear_temp_dirs: true,
            clear_browser_sessions: true,
        }
    }
}

impl WinOptProfile {
    pub fn load_or_default(path: Option<&Path>) -> Result<Self> {
        match path {
            Some(p) => {
                let raw = fs::read_to_string(p)
                    .with_context(|| format!("Failed to read profile: {}", p.display()))?;
                toml::from_str(&raw)
                    .with_context(|| format!("Failed to parse profile TOML: {}", p.display()))
            }
            None => Ok(Self::default()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let content = toml::to_string_pretty(self).context("Failed to serialize profile")?;
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, content)
            .with_context(|| format!("Failed to write profile: {}", path.display()))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ActionOutcome {
    pub step: String,
    pub command: String,
    pub dry_run: bool,
    pub success: bool,
    pub detail: String,
}

/// Executes Windows commands or simulates them safely when `dry_run` is true.
pub struct SystemRunner {
    pub dry_run: bool,
}

impl SystemRunner {
    pub fn new(dry_run: bool) -> Self {
        Self { dry_run }
    }

    pub fn run(&self, step: &str, program: &str, args: &[&str]) -> ActionOutcome {
        let command = format!("{} {}", program, args.join(" "));
        if self.dry_run {
            return ActionOutcome {
                step: step.to_string(),
                command,
                dry_run: true,
                success: true,
                detail: "Dry-run: command planned, not executed".to_string(),
            };
        }

        #[cfg(not(windows))]
        {
            ActionOutcome {
                step: step.to_string(),
                command,
                dry_run: false,
                success: false,
                detail: "Skipped: live execution requires Windows 11".to_string(),
            }
        }

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;

            match Command::new(program)
                .args(args)
                .creation_flags(CREATE_NO_WINDOW)
                .output()
            {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    let detail = if out.status.success() {
                        if stdout.is_empty() {
                            "OK".to_string()
                        } else {
                            stdout
                        }
                    } else if !stderr.is_empty() {
                        stderr
                    } else {
                        format!("Exited with status {}", out.status)
                    };
                    ActionOutcome {
                        step: step.to_string(),
                        command,
                        dry_run: false,
                        success: out.status.success(),
                        detail,
                    }
                }
                Err(e) => ActionOutcome {
                    step: step.to_string(),
                    command,
                    dry_run: false,
                    success: false,
                    detail: format!("Failed to spawn process: {e}"),
                },
            }
        }
    }

    pub fn run_powershell(&self, step: &str, script: &str) -> ActionOutcome {
        self.run(
            step,
            "powershell.exe",
            &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script],
        )
    }
}

/// Strictly validates Appx package identifiers to prevent PowerShell command injection.
pub fn is_safe_package_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

struct RegEdit {
    step: &'static str,
    key: &'static str,
    value_name: &'static str,
    reg_type: &'static str,
    data: &'static str,
}

const GAMING_REG_EDITS: &[RegEdit] = &[
    RegEdit {
        step: "MMCSS: Reserve 0% CPU for background throttling",
        key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        value_name: "SystemResponsiveness",
        reg_type: "REG_DWORD",
        data: "0",
    },
    RegEdit {
        step: "MMCSS: Disable network throttling for low-latency gaming",
        key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile",
        value_name: "NetworkThrottlingIndex",
        reg_type: "REG_DWORD",
        data: "0xffffffff",
    },
    RegEdit {
        step: "MMCSS Games: High GPU Priority (8)",
        key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
        value_name: "GPU Priority",
        reg_type: "REG_DWORD",
        data: "8",
    },
    RegEdit {
        step: "MMCSS Games: High CPU Priority (6)",
        key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
        value_name: "Priority",
        reg_type: "REG_DWORD",
        data: "6",
    },
    RegEdit {
        step: "MMCSS Games: High Scheduling Category",
        key: r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games",
        value_name: "Scheduling Category",
        reg_type: "REG_SZ",
        data: "High",
    },
];

const TELEMETRY_AND_UI_EDITS: &[RegEdit] = &[
    RegEdit {
        step: "Disable Windows Telemetry (AllowTelemetry=0)",
        key: r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection",
        value_name: "AllowTelemetry",
        reg_type: "REG_DWORD",
        data: "0",
    },
    RegEdit {
        step: "Disable Windows 11 Widgets / News & Interests",
        key: r"HKLM\SOFTWARE\Policies\Microsoft\Dsh",
        value_name: "AllowNewsAndInterests",
        reg_type: "REG_DWORD",
        data: "0",
    },
    RegEdit {
        step: "Disable Windows Copilot policy",
        key: r"HKCU\Software\Policies\Microsoft\Windows\WindowsCopilot",
        value_name: "TurnOffWindowsCopilot",
        reg_type: "REG_DWORD",
        data: "1",
    },
    RegEdit {
        step: "Disable Edge Startup Boost",
        key: r"HKLM\SOFTWARE\Policies\Microsoft\Edge",
        value_name: "StartupBoostEnabled",
        reg_type: "REG_DWORD",
        data: "0",
    },
    RegEdit {
        step: "Disable Consumer Features (auto-installed Store promo apps)",
        key: r"HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent",
        value_name: "DisableWindowsConsumerFeatures",
        reg_type: "REG_DWORD",
        data: "1",
    },
];

const GAME_DVR_EDITS: &[RegEdit] = &[
    RegEdit {
        step: "Disable GameDVR background capture (HKCU)",
        key: r"HKCU\System\GameConfigStore",
        value_name: "GameDVR_Enabled",
        reg_type: "REG_DWORD",
        data: "0",
    },
    RegEdit {
        step: "Disable GameDVR policy (HKLM)",
        key: r"HKLM\SOFTWARE\Policies\Microsoft\Windows\GameDVR",
        value_name: "AllowGameDVR",
        reg_type: "REG_DWORD",
        data: "0",
    },
];

fn apply_reg(edit: &RegEdit, runner: &SystemRunner) -> ActionOutcome {
    runner.run(
        edit.step,
        "reg.exe",
        &[
            "add",
            edit.key,
            "/v",
            edit.value_name,
            "/t",
            edit.reg_type,
            "/d",
            edit.data,
            "/f",
        ],
    )
}

pub fn run_debloat(profile: &WinOptProfile, runner: &SystemRunner) -> Vec<ActionOutcome> {
    let mut outcomes = Vec::new();

    for pkg in &profile.bloatware_packages {
        if !is_safe_package_name(pkg) {
            outcomes.push(ActionOutcome {
                step: format!("Remove Appx: {pkg}"),
                command: String::new(),
                dry_run: runner.dry_run,
                success: false,
                detail: "Rejected: invalid package name characters".to_string(),
            });
            continue;
        }
        let ps = if profile.remove_provisioned {
            format!(
                "Get-AppxPackage -AllUsers '*{pkg}*' | Remove-AppxPackage -AllUsers -ErrorAction SilentlyContinue; \
                 Get-AppxProvisionedPackage -Online | Where-Object {{ $_.DisplayName -like '*{pkg}*' }} | Remove-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue"
            )
        } else {
            format!(
                "Get-AppxPackage -AllUsers '*{pkg}*' | Remove-AppxPackage -AllUsers -ErrorAction SilentlyContinue"
            )
        };
        outcomes.push(runner.run_powershell(&format!("Remove Appx: {pkg}"), &ps));
    }

    if profile.remove_onedrive {
        let ps = "Stop-Process -Name OneDrive -Force -ErrorAction SilentlyContinue; \
                  $setup = \"$env:SystemRoot\\SysWOW64\\OneDriveSetup.exe\"; \
                  if (-not (Test-Path $setup)) { $setup = \"$env:SystemRoot\\System32\\OneDriveSetup.exe\" }; \
                  if (Test-Path $setup) { Start-Process $setup '/uninstall' -Wait }";
        outcomes.push(runner.run_powershell("Remove OneDrive", ps));
    }

    outcomes
}

pub fn run_optimize(profile: &WinOptProfile, runner: &SystemRunner) -> Vec<ActionOutcome> {
    let mut outcomes = Vec::new();
    let stamp = Utc::now().format("%Y%m%d_%H%M%S");
    let backup_file = format!(r"{}\mmcss_backup_{stamp}.reg", profile.backup_dir);
    let backup_ps = format!(
        "New-Item -ItemType Directory -Force -Path '{}' | Out-Null; \
         reg.exe export 'HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile' '{}' /y",
        profile.backup_dir, backup_file
    );
    outcomes.push(runner.run_powershell("Backup MMCSS registry key", &backup_ps));

    if profile.ultimate_performance_power {
        let ps = "$guid = 'e9a42b02-d5df-448d-aa00-03f14749eb61'; \
                  powercfg -duplicatescheme $guid 2>$null | Out-Null; \
                  powercfg -setactive $guid";
        outcomes.push(runner.run_powershell("Enable Ultimate Performance power plan", ps));
    }

    if profile.gaming_registry_tweaks {
        for edit in GAMING_REG_EDITS {
            outcomes.push(apply_reg(edit, runner));
        }
    }

    if profile.disable_telemetry_and_ui_bloat {
        for edit in TELEMETRY_AND_UI_EDITS {
            outcomes.push(apply_reg(edit, runner));
        }
    }

    if profile.disable_game_dvr {
        for edit in GAME_DVR_EDITS {
            outcomes.push(apply_reg(edit, runner));
        }
    }

    for svc in &profile.disable_services {
        outcomes.push(runner.run(&format!("Stop service: {svc}"), "sc.exe", &["stop", svc]));
        outcomes.push(runner.run(
            &format!("Disable service: {svc}"),
            "sc.exe",
            &["config", svc, "start=", "disabled"],
        ));
    }

    outcomes
}

pub fn run_cleanup(profile: &WinOptProfile, runner: &SystemRunner) -> Vec<ActionOutcome> {
    let mut outcomes = Vec::new();

    for proc_name in &profile.cleanup_processes {
        outcomes.push(runner.run(
            &format!("Terminate process: {proc_name}"),
            "taskkill.exe",
            &["/F", "/T", "/IM", proc_name],
        ));
    }

    if profile.clear_temp_dirs {
        let ps = "Remove-Item -Path \"$env:TEMP\\*\" -Recurse -Force -ErrorAction SilentlyContinue; \
                  Remove-Item -Path \"$env:SystemRoot\\Temp\\*\" -Recurse -Force -ErrorAction SilentlyContinue";
        outcomes.push(runner.run_powershell("Clear user and Windows temp directories", ps));
    }

    if profile.clear_browser_sessions {
        let ps = "$paths = @(\
                    \"$env:LOCALAPPDATA\\Google\\Chrome\\User Data\\Default\\Sessions\", \
                    \"$env:LOCALAPPDATA\\Google\\Chrome\\User Data\\Default\\Cache\", \
                    \"$env:LOCALAPPDATA\\Microsoft\\Edge\\User Data\\Default\\Sessions\", \
                    \"$env:LOCALAPPDATA\\Microsoft\\Edge\\User Data\\Default\\Cache\"\
                  ); \
                  foreach ($p in $paths) { if (Test-Path $p) { Remove-Item -Path $p -Recurse -Force -ErrorAction SilentlyContinue } }";
        outcomes.push(runner.run_powershell("Clear Chrome/Edge session & cache directories", ps));
    }

    outcomes
}

pub fn run_apply_all(profile: &WinOptProfile, runner: &SystemRunner) -> Vec<ActionOutcome> {
    let mut outcomes = run_debloat(profile, runner);
    outcomes.extend(run_optimize(profile, runner));
    outcomes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_roundtrips_toml() {
        let profile = WinOptProfile::default();
        let encoded = toml::to_string_pretty(&profile).unwrap();
        let decoded: WinOptProfile = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded.profile_name, "win11-gaming-clean");
        assert_eq!(decoded.bloatware_packages.len(), 23);
        assert_eq!(decoded.disable_services.len(), 8);
    }

    #[test]
    fn dry_run_apply_all_and_cleanup_plan_expected_steps() {
        let profile = WinOptProfile::default();
        let runner = SystemRunner::new(true);

        let all = run_apply_all(&profile, &runner);
        let cleanup = run_cleanup(&profile, &runner);

        assert!(all.iter().all(|o| o.dry_run && o.success));
        assert!(cleanup.iter().all(|o| o.dry_run && o.success));
        assert_eq!(all.len(), 54);
        assert_eq!(cleanup.len(), 8);
    }

    #[test]
    fn debloat_rejects_malicious_package_names() {
        let mut profile = WinOptProfile::default();
        profile.remove_onedrive = false;
        profile.bloatware_packages = vec![
            "Microsoft.BingNews".into(),
            "foo; calc.exe".into(),
            "bad'$(whoami)".into(),
            "".into(),
        ];
        let runner = SystemRunner::new(true);
        let out = run_debloat(&profile, &runner);
        assert_eq!(out.len(), 4);
        assert!(out[0].success);
        assert!(!out[1].success);
        assert!(!out[2].success);
        assert!(!out[3].success);
    }
}
