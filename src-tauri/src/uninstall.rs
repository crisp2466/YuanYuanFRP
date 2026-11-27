//! Command-line uninstaller, invoked as `yuanyuanfrp.exe --uninstall [--yes]`.

use std::process::Command;

const APP_NAME: &str = "YuanYuanFRP";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\YuanYuanFRP";

/// Runs PowerShell with a script, hiding the window.
fn powershell(script: &str) -> std::io::Result<std::process::Output> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-Command",
        script,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.output()
}

fn remove_shortcuts() -> Result<(), String> {
    let script = format!(
        r#"
$ErrorActionPreference = 'SilentlyContinue'
$name = '{name}'
$desktop = [Environment]::GetFolderPath('Desktop')
if ($desktop) {{ Remove-Item -LiteralPath (Join-Path $desktop ($name + '.lnk')) -Force }}
$programs = [Environment]::GetFolderPath('Programs')
if ($programs) {{
  $folder = Join-Path $programs $name
  Remove-Item -LiteralPath (Join-Path $folder ($name + '.lnk')) -Force
  if ((Test-Path -LiteralPath $folder) -and -not (Get-ChildItem -LiteralPath $folder -Force)) {{
    Remove-Item -LiteralPath $folder -Force
  }}
}}
exit 0
"#,
        name = APP_NAME
    );
    powershell(&script).map_err(|e| e.to_string())?;
    Ok(())
}

fn remove_run_entry() -> Result<(), String> {
    let script = format!(
        r#"
Remove-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name '{name}' -Force -ErrorAction SilentlyContinue
Remove-Item -Path 'HKCU:\{key}' -Recurse -Force -ErrorAction SilentlyContinue
exit 0
"#,
        name = APP_NAME,
        key = UNINSTALL_KEY
    );
    powershell(&script).map_err(|e| e.to_string())?;
    Ok(())
}

fn stop_running_instances() {
    let _ = powershell("Get-Process -Name 'YuanYuanFRP','yuanyuanfrp','frpc' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue; exit 0");
}

fn remove_install_dir(dir: &std::path::Path) {
    // A running exe cannot delete itself, so hand the removal to a detached
    // PowerShell that retries briefly.
    let quoted = dir.to_string_lossy().replace('\'', "''");
    let script = format!(
        r#"
Start-Sleep -Seconds 2
for ($i = 0; $i -lt 15; $i++) {{
  if (-not (Test-Path -LiteralPath '{q}')) {{ break }}
  Remove-Item -LiteralPath '{q}' -Recurse -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 600
}}
"#,
        q = quoted
    );

    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_BREAKAWAY_FROM_JOB);
    }
    let _ = cmd.spawn();
}

fn confirm() -> bool {
    // MessageBoxW: MB_YESNO | MB_ICONQUESTION
    let script = format!(
        r#"
Add-Type -AssemblyName System.Windows.Forms
$r = [System.Windows.Forms.MessageBox]::Show('确定要卸载 {name} 吗？','卸载 {name}',4,32)
if ($r -eq 'Yes') {{ exit 0 }} else {{ exit 1 }}
"#,
        name = APP_NAME
    );
    match powershell(&script) {
        Ok(out) => out.status.success(),
        Err(_) => false,
    }
}

/// Entry point for `--uninstall`. Returns the process exit code.
pub fn run(assume_yes: bool) -> i32 {
    if !assume_yes && !confirm() {
        return 1;
    }

    stop_running_instances();
    let _ = remove_shortcuts();
    let _ = remove_run_entry();

    let install_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    // Delete everything we can immediately, then schedule the rest.
    if let Some(dir) = &install_dir {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let _ = std::fs::remove_dir_all(&path);
                } else {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        remove_install_dir(dir);
    }

    0
}
