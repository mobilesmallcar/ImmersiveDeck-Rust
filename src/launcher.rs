use std::os::windows::process::CommandExt;
use std::path::Path;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER, KEY_SET_VALUE,
    REG_SZ,
};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, OpenProcessToken};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, ShellExecuteW, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM,
    FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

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

/// Returns `true` if the current `ImmersiveDeck.exe` process is running with an elevated (Administrator / 0x3000) token.
pub fn is_current_process_elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elev = TOKEN_ELEVATION::default();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some(&mut elev as *mut TOKEN_ELEVATION as *mut _),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elev.TokenIsElevated != 0
    }
}

fn ps_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Pure builder for the elevated Task Scheduler setup/revert PowerShell script used by
/// `--apply-elevated-autostart` / `--revert-elevated-autostart`.
pub fn build_elevated_autostart_ps_script(enable: bool, exe_path: &Path, exclude_pid: u32) -> String {
    let exe_q = ps_single_quote(&exe_path.to_string_lossy());
    let dir_str = exe_path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string());
    let dir_q = ps_single_quote(&dir_str);
    let run_level = if enable { "Highest" } else { "Limited" };
    let remove_hkcu_run = if enable {
        "Remove-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run' -Name 'ImmersiveDeck' -ErrorAction SilentlyContinue;"
    } else {
        ""
    };
    format!(
        concat!(
            "$ErrorActionPreference='Continue';",
            "$exe={exe_q};$dir={dir_q};$exPid={exclude_pid};",
            "$p=New-ScheduledTaskPrincipal -UserId $env:USERNAME -LogonType Interactive -RunLevel {run_level};",
            "$act=New-ScheduledTaskAction -Execute $exe -Argument '--tray' -WorkingDirectory $dir;",
            "$trg=New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME;",
            "$set=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Seconds 0);",
            "Register-ScheduledTask -TaskName 'ImmersiveDeck_CyberusService' -Action $act -Trigger $trg -Principal $p -Settings $set -Force | Out-Null;",
            "Enable-ScheduledTask -TaskName 'ImmersiveDeck_CyberusService' -ErrorAction SilentlyContinue | Out-Null;",
            "if(Get-ScheduledTask -TaskName 'ImmersiveDeck_Guardian' -ErrorAction SilentlyContinue){{",
            "  Set-ScheduledTask -TaskName 'ImmersiveDeck_Guardian' -Principal $p | Out-Null;",
            "  Enable-ScheduledTask -TaskName 'ImmersiveDeck_Guardian' -ErrorAction SilentlyContinue | Out-Null;",
            "}};",
            "{remove_hkcu_run}",
            "Get-CimInstance Win32_Process -Filter \"Name='pythonw.exe'\" -ErrorAction SilentlyContinue | Where-Object {{ $_.CommandLine -like '*cyberus_guardian.py*' }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }};",
            "Stop-Process -Name 'deck-alttab' -Force -ErrorAction SilentlyContinue;",
            "Get-Process -Name 'ImmersiveDeck','immersive-deck' -ErrorAction SilentlyContinue | Where-Object {{ $_.Id -ne $exPid }} | ForEach-Object {{ Stop-Process -Id $_.Id -Force -ErrorAction SilentlyContinue }};",
            "Start-Sleep -Milliseconds 550;",
            "if(Get-ScheduledTask -TaskName 'ImmersiveDeck_Guardian' -ErrorAction SilentlyContinue){{",
            "  Start-ScheduledTask -TaskName 'ImmersiveDeck_Guardian';",
            "  Start-Sleep -Seconds 2;",
            "}};",
            "if(-not (Get-Process -Name 'ImmersiveDeck','immersive-deck' -ErrorAction SilentlyContinue | Where-Object {{ $_.Id -ne $exPid }})){{",
            "  Start-ScheduledTask -TaskName 'ImmersiveDeck_CyberusService';",
            "}}"
        ),
        exe_q = exe_q,
        dir_q = dir_q,
        exclude_pid = exclude_pid,
        run_level = run_level,
        remove_hkcu_run = remove_hkcu_run,
    )
}

/// Executes the elevated Task Scheduler update (invoked by `--apply-elevated-autostart` or `--revert-elevated-autostart`).
pub fn apply_elevated_autostart_cli(enable: bool, exe_path: &Path) -> Result<(), String> {
    let my_pid = unsafe { GetCurrentProcessId() };
    let script = build_elevated_autostart_ps_script(enable, exe_path, my_pid);
    let out = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| format!("无法执行权限配置: {}", e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("权限配置退出码: {:?}", out.status.code())
        } else {
            stderr
        });
    }
    Ok(())
}

/// Triggers the official Windows UAC `"runas"` elevation prompt on `current_exe()` to switch
/// `ImmersiveDeck` between Highest (`0x3000`, zero-UAC boot auto-start) and Limited (`0x2000`) modes.
pub fn launch_self_elevated_mode(enable: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("无法获取主程序路径: {}", e))?;
    let flag = if enable {
        "--apply-elevated-autostart"
    } else {
        "--revert-elevated-autostart"
    };
    let verb_w = wide_z("runas");
    let target_w = wide_z(&exe.to_string_lossy());
    let args_w = wide_z(flag);
    let work_dir_w = exe
        .parent()
        .filter(|p| p.is_dir())
        .and_then(|p| p.to_str())
        .map(wide_z);

    unsafe {
        let hinst = ShellExecuteW(
            None,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            PCWSTR(args_w.as_ptr()),
            work_dir_w.as_ref().map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
            SW_HIDE,
        );
        let code = hinst.0 as isize;
        if code <= 32 {
            return Err(if code == 5 {
                "已取消系统管理员授权（UAC）".into()
            } else {
                format!("无法发起管理员授权 (code {})", code)
            });
        }
    }
    Ok(())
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

    #[test]
    fn elevated_autostart_script_enables_highest_and_escapes_quotes() {
        let exe = Path::new(r"D:\My 'Apps'\ImmersiveDeck\ImmersiveDeck.exe");
        let ps = build_elevated_autostart_ps_script(true, exe, 4242);
        assert!(ps.contains("-RunLevel Highest"));
        assert!(ps.contains("D:\\My ''Apps''\\ImmersiveDeck\\ImmersiveDeck.exe"));
        assert!(ps.contains("ImmersiveDeck_CyberusService"));
        assert!(ps.contains("$exPid=4242"));
        assert!(ps.contains("Remove-ItemProperty"));
        assert!(!ps.contains("-RunLevel Limited"));
    }

    #[test]
    fn elevated_autostart_script_reverts_cleanly_to_limited() {
        let exe = Path::new(r"C:\Tools\ImmersiveDeck.exe");
        let ps = build_elevated_autostart_ps_script(false, exe, 9001);
        assert!(ps.contains("-RunLevel Limited"));
        assert!(ps.contains("$exPid=9001"));
        assert!(ps.contains("Start-ScheduledTask -TaskName 'ImmersiveDeck_CyberusService'"));
        assert!(!ps.contains("-RunLevel Highest"));
        // Smoke-check token query never panics
        let _ = is_current_process_elevated();
    }
}
