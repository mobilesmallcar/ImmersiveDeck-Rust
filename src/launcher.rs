use std::path::Path;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_SET_VALUE,
    REG_SZ,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, ShellExecuteW, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn launch_target(target: &str, args: Option<&str>) -> Result<(), String> {
    launch_target_with_verb(target, args, "open")
}

/// Launches a target via the official Windows `"runas"` ShellExecuteW verb (triggers standard Windows UAC prompt).
pub fn launch_target_elevated(target: &str, args: Option<&str>) -> Result<(), String> {
    launch_target_with_verb(target, args, "runas")
}

fn launch_target_with_verb(target: &str, args: Option<&str>, verb: &str) -> Result<(), String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("启动路径不能为空".into());
    }
    let verb_w = wide_z(verb);
    let target_w = wide_z(trimmed);
    let args_w = args.filter(|a| !a.trim().is_empty()).map(wide_z);
    let work_dir_w = Path::new(trimmed)
        .parent()
        .filter(|p| p.is_dir())
        .and_then(|p| p.to_str())
        .map(wide_z);

    unsafe {
        let hinst = ShellExecuteW(
            None,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            args_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
            work_dir_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
            SW_SHOWNORMAL,
        );
        if (hinst.0 as isize) <= 32 {
            return Err(format!("无法启动目标: {} (code {})", trimmed, hinst.0 as isize));
        }
    }
    Ok(())
}

pub fn set_auto_start(enabled: bool, exe_path: &Path) -> Result<(), String> {
    let subkey = wide_z(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let val_name = wide_z("ImmersiveDeck");
    unsafe {
        let mut hkey = Default::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), 0, KEY_SET_VALUE, &mut hkey)
            .ok()
            .map_err(|e| format!("打开注册表失败: {}", e))?;

        let res = if enabled {
            let cmd = format!("\"{}\" --tray", exe_path.to_string_lossy());
            let data_w = wide_z(&cmd);
            let bytes = std::slice::from_raw_parts(data_w.as_ptr() as *const u8, data_w.len() * 2);
            RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes))
                .ok()
                .map_err(|e| format!("写入开机自启失败: {}", e))
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr()));
            Ok(())
        };
        let _ = RegCloseKey(hkey);
        res
    }
}

pub fn pick_path_dialog(kind: &str) -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let mut opts = dialog.GetOptions().ok()?;
        opts |= FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST;
        if kind == "folder" {
            opts |= FOS_PICKFOLDERS;
        }
        dialog.SetOptions(opts).ok()?;

        let (label, pattern) = match kind {
            "cover" => ("图片文件", "*.jpg;*.jpeg;*.png;*.webp"),
            "video" => ("视频或图片", "*.mp4;*.webm;*.jpg;*.jpeg;*.png;*.webp"),
            "exe" => ("程序或快捷方式", "*.exe;*.lnk;*.bat;*.cmd"),
            _ => ("所有文件", "*.*"),
        };
        let label_w = wide_z(label);
        let pat_w = wide_z(pattern);
        if kind != "folder" {
            let specs = [COMDLG_FILTERSPEC {
                pszName: PCWSTR(label_w.as_ptr()),
                pszSpec: PCWSTR(pat_w.as_ptr()),
            }];
            let _ = dialog.SetFileTypes(&specs);
        }

        dialog.Show(None).ok()?;
        let item = dialog.GetResult().ok()?;
        let raw: PWSTR = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let mut len = 0usize;
        while *raw.0.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(raw.0, len);
        let path = String::from_utf16_lossy(slice);
        CoTaskMemFree(Some(raw.0 as *const _));
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_rejects_empty_target() {
        assert!(launch_target("   ", None).is_err());
    }
}
