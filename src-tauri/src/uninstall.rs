//! Command-line entry point for the registered NSIS uninstaller.

#[cfg(any(windows, test))]
use std::{fs, io, path::Path, process::Command};

/// NSIS stores its uninstall metadata under HKCU for per-user installs and
/// under HKLM for machine-wide ones. The 32-bit installer writes through the
/// 32-bit registry view, so both HKLM views are checked.
#[cfg(windows)]
const UNINSTALL_KEYS: [(winreg::HKEY, &str); 3] = [
    (
        winreg::enums::HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\YuanYuanFRP",
    ),
    (
        winreg::enums::HKEY_LOCAL_MACHINE,
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\YuanYuanFRP",
    ),
    (
        winreg::enums::HKEY_LOCAL_MACHINE,
        r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\YuanYuanFRP",
    ),
];

#[cfg(any(windows, test))]
fn uninstall_command(exe: &Path, install_dir: &Path, assume_yes: bool) -> io::Result<Command> {
    let exe = exe.canonicalize()?;
    let install_dir = install_dir.canonicalize()?;
    if exe.parent() != Some(install_dir.as_path()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "当前程序不在注册的 YuanYuanFRP 安装目录中",
        ));
    }

    let uninstaller = install_dir.join("uninstall.exe");
    if !fs::symlink_metadata(&uninstaller)?.file_type().is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "安装目录中的卸载程序无效",
        ));
    }

    let mut command = Command::new(uninstaller);
    command.current_dir(std::env::temp_dir());
    if assume_yes {
        command.arg("/S");
    }
    Ok(command)
}

/// Starts the uninstaller. The NSIS installer runs at `highest` execution level,
/// so CreateProcess refuses to start it from an unelevated app with
/// ERROR_ELEVATION_REQUIRED; the shell can show the UAC prompt for that case.
#[cfg(windows)]
fn spawn_uninstaller(install_dir: &Path, assume_yes: bool) -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let mut command = uninstall_command(&exe, install_dir, assume_yes)?;
    match command.spawn() {
        Ok(_) => Ok(()),
        Err(error) if error.raw_os_error() == Some(740) => {
            shell_execute(&install_dir.join("uninstall.exe"), assume_yes)
        }
        Err(error) => Err(error),
    }
}

#[cfg(windows)]
fn shell_execute(uninstaller: &Path, assume_yes: bool) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    use windows_sys::Win32::UI::Shell::ShellExecuteW;

    fn wide(value: &std::ffi::OsStr) -> Vec<u16> {
        value.encode_wide().chain(std::iter::once(0)).collect()
    }

    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file = wide(uninstaller.as_os_str());
    let parameters: Vec<u16> = if assume_yes {
        "/S\0".encode_utf16().collect()
    } else {
        vec![0]
    };
    let directory = wide(std::env::temp_dir().as_os_str());
    // SAFETY: every string is NUL-terminated and outlives the call.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            parameters.as_ptr(),
            directory.as_ptr(),
            1, // SW_SHOWNORMAL
        )
    };
    if result as isize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
fn launch(assume_yes: bool) -> io::Result<()> {
    use winreg::RegKey;

    let mut last_error = None;
    for (root, key_path) in UNINSTALL_KEYS {
        let Ok(key) = RegKey::predef(root).open_subkey(key_path) else {
            continue;
        };
        let Ok(registered_dir) = key.get_value::<String, _>("InstallLocation") else {
            continue;
        };
        // NSIS quotes the path when writing InstallLocation.
        let registered_dir = Path::new(registered_dir.trim_matches('"'));
        // Only the entry that owns this executable validates; a stale entry for
        // another install mode is skipped.
        match spawn_uninstaller(registered_dir, assume_yes) {
            Ok(()) => return Ok(()),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.unwrap_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "未找到 YuanYuanFRP 的安装信息")
    }))
}

/// Return success when NSIS was launched. NSIS owns the cleanup and its exit status.
#[cfg(windows)]
pub fn run(assume_yes: bool) -> i32 {
    match launch(assume_yes) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("无法启动 YuanYuanFRP 卸载程序: {error}");
            1
        }
    }
}

#[cfg(not(windows))]
pub fn run(_assume_yes: bool) -> i32 {
    eprintln!("YuanYuanFRP 的 NSIS 卸载命令仅适用于 Windows");
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_only_the_registered_uninstaller_and_preserves_silent_mode() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "yuanyuanfrp-uninstall-test-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        let result = (|| {
            let installed = root.join("installed");
            let portable = root.join("portable");
            fs::create_dir(&installed)?;
            fs::create_dir(&portable)?;
            let installed_exe = installed.join("yuanyuanfrp.exe");
            let portable_exe = portable.join("yuanyuanfrp.exe");
            let uninstaller = installed.join("uninstall.exe");
            for path in [&installed_exe, &portable_exe, &uninstaller] {
                fs::write(path, b"fixture")?;
            }

            let quiet = uninstall_command(&installed_exe, &installed, true)?;
            assert_eq!(quiet.get_program(), uninstaller.canonicalize()?.as_os_str());
            assert_eq!(quiet.get_args().collect::<Vec<_>>(), ["/S"]);
            let interactive = uninstall_command(&installed_exe, &installed, false)?;
            assert_eq!(interactive.get_args().count(), 0);
            assert!(uninstall_command(&portable_exe, &installed, true).is_err());

            fs::remove_file(&uninstaller)?;
            assert!(uninstall_command(&installed_exe, &installed, true).is_err());
            Ok::<_, io::Error>(())
        })();
        fs::remove_dir_all(root).unwrap();
        result.unwrap();
    }
}
