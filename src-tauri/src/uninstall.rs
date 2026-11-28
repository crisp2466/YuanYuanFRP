//! Command-line entry point for the registered per-user NSIS uninstaller.

#[cfg(any(windows, test))]
use std::{fs, io, path::Path, process::Command};

#[cfg(windows)]
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\YuanYuanFRP";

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

#[cfg(windows)]
fn launch(assume_yes: bool) -> io::Result<()> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey(UNINSTALL_KEY)?;
    // NSIS quotes the path when writing InstallLocation.
    let registered_dir: String = key.get_value("InstallLocation")?;
    let registered_dir = registered_dir.trim_matches('"');
    let exe = std::env::current_exe()?;
    let mut command = uninstall_command(&exe, Path::new(registered_dir), assume_yes)?;
    // Exit promptly so NSIS can remove the executable that launched it.
    command.spawn()?;
    Ok(())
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
