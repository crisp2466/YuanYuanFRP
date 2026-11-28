//! Per-user autostart integration.

#[cfg(windows)]
mod imp {
    use std::io::ErrorKind;

    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "YuanYuanFRP";

    pub fn enable(exe_path: &str, minimized: bool) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey_with_flags(RUN_KEY, KEY_SET_VALUE)
            .map_err(|error| format!("无法打开开机自启注册表项: {error}"))?;
        let mut data = format!("\"{}\"", exe_path);
        if minimized {
            data.push_str(" --minimized");
        }
        key.set_value(VALUE_NAME, &data)
            .map_err(|error| format!("无法写入开机自启注册表值: {error}"))
    }

    pub fn disable() -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let key = match hkcu.open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE) {
            Ok(key) => key,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(format!("无法打开开机自启注册表项: {error}")),
        };
        match key.delete_value(VALUE_NAME) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            Err(error) => Err(format!("无法删除开机自启注册表值: {error}")),
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn enable(_exe_path: &str, _minimized: bool) -> Result<(), String> {
        Ok(())
    }
    pub fn disable() -> Result<(), String> {
        Ok(())
    }
}

pub use imp::{disable, enable};
