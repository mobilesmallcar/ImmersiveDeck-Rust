import ctypes
from ctypes import wintypes
import os
import subprocess
import sys
import time

CREATE_NO_WINDOW = 0x08000000
DETACHED_PROCESS = 0x00000008
CREATE_NEW_PROCESS_GROUP = 0x00000200
TH32CS_SNAPPROCESS = 0x00000002
SYNCHRONIZE = 0x00100000
WAIT_OBJECT_0 = 0x00000000
ERROR_ALREADY_EXISTS = 183
SW_SHOW = 5


class PROCESSENTRY32W(ctypes.Structure):
    _fields_ = [
        ("dwSize", wintypes.DWORD),
        ("cntUsage", wintypes.DWORD),
        ("th32ProcessID", wintypes.DWORD),
        ("th32DefaultHeapID", ctypes.c_size_t),
        ("th32ModuleID", wintypes.DWORD),
        ("cntThreads", wintypes.DWORD),
        ("th32ParentProcessID", wintypes.DWORD),
        ("pcPriClassBase", wintypes.LONG),
        ("dwFlags", wintypes.DWORD),
        ("szExeFile", wintypes.WCHAR * 260),
    ]


def default_data_dir() -> str:
    local = os.environ.get("LOCALAPPDATA", "")
    if local:
        return os.path.join(local, "ImmersiveDeck")
    return os.path.expanduser(r"~\AppData\Local\ImmersiveDeck")


def resolve_deck_exe() -> str:
    if len(sys.argv) > 1 and sys.argv[1] and os.path.isfile(sys.argv[1]):
        return os.path.abspath(sys.argv[1])
    here = os.path.dirname(os.path.abspath(__file__))
    candidates = [
        os.path.join(here, "ImmersiveDeck.exe"),
        os.path.join(here, "immersive-deck.exe"),
        os.path.join(os.path.dirname(here), "ImmersiveDeck.exe"),
        os.path.join(os.path.dirname(here), "target", "release", "immersive-deck.exe"),
    ]
    env_dir = os.environ.get("IMDECK_INSTALL_DIR", "").strip()
    if env_dir:
        candidates.append(os.path.join(env_dir, "ImmersiveDeck.exe"))
    local_app = os.environ.get("LOCALAPPDATA", "").strip()
    if local_app:
        candidates.append(os.path.join(local_app, "Programs", "ImmersiveDeck", "ImmersiveDeck.exe"))
    for c in candidates:
        if os.path.isfile(c):
            return os.path.abspath(c)
    return os.path.abspath(os.path.join(here, "ImmersiveDeck.exe"))


def find_immersivedeck_pids() -> list[int]:
    """Pure Win32 Toolhelp32 snapshot (<0.05ms, zero child processes, zero console flashes)."""
    if os.name != "nt":
        return []
    k32 = ctypes.windll.kernel32
    snap = k32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if snap == ctypes.c_void_p(-1).value or snap == -1:
        return []
    pids: list[int] = []
    try:
        pe = PROCESSENTRY32W()
        pe.dwSize = ctypes.sizeof(PROCESSENTRY32W)
        if k32.Process32FirstW(snap, ctypes.byref(pe)):
            while True:
                name = pe.szExeFile.lower()
                if name in ("immersivedeck.exe", "immersive-deck.exe"):
                    pids.append(int(pe.th32ProcessID))
                if not k32.Process32NextW(snap, ctypes.byref(pe)):
                    break
    finally:
        k32.CloseHandle(snap)
    return pids


def wait_for_pid_exit(pid: int, timeout_ms: int = 3000) -> bool:
    """Blocks at 0.00% CPU on the kernel process handle; wakes in <5ms if ImmersiveDeck exits."""
    if os.name != "nt" or pid <= 0:
        time.sleep(timeout_ms / 1000.0)
        return False
    k32 = ctypes.windll.kernel32
    h_proc = k32.OpenProcess(SYNCHRONIZE, False, int(pid))
    if not h_proc:
        return True
    try:
        rc = k32.WaitForSingleObject(h_proc, int(timeout_ms))
        return rc == WAIT_OBJECT_0
    finally:
        k32.CloseHandle(h_proc)


def restore_windows_taskbar() -> None:
    """Instantly restores Windows primary & secondary taskbars so user is NEVER left on a bare desktop."""
    if os.name != "nt":
        return
    u32 = ctypes.windll.user32
    primary = u32.FindWindowW("Shell_TrayWnd", None)
    if primary:
        u32.ShowWindow(primary, SW_SHOW)
    sec = 0
    while True:
        sec = u32.FindWindowExW(None, sec, "Shell_SecondaryTrayWnd", None)
        if not sec:
            break
        u32.ShowWindow(sec, SW_SHOW)


def launch_immersivedeck(exe_path: str | None = None) -> bool:
    """Starts ImmersiveDeck.exe outside any ephemeral shell Job Object with zero console flash."""
    target = exe_path or resolve_deck_exe()
    # 1. Prefer Windows Task Scheduler service launch so child lives directly under interactive logon session
    try:
        res = subprocess.run(
            ["schtasks", "/run", "/tn", "ImmersiveDeck_CyberusService"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            creationflags=CREATE_NO_WINDOW,
            timeout=4,
        )
        if res.returncode == 0:
            for _ in range(12):
                time.sleep(0.15)
                if find_immersivedeck_pids():
                    return True
    except Exception:
        pass

    # 2. Portable / direct detached fallback if scheduled task isn't registered
    if os.path.isfile(target):
        try:
            subprocess.Popen(
                [target, "--tray"],
                cwd=os.path.dirname(target),
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                stdin=subprocess.DEVNULL,
                creationflags=DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW,
                close_fds=True,
            )
            for _ in range(12):
                time.sleep(0.15)
                if find_immersivedeck_pids():
                    return True
        except Exception:
            return False
    return False


def get_system_boot_timestamp() -> float | None:
    """Returns approximate UNIX timestamp of current Windows boot via GetTickCount64 (<0.01ms, zero subprocesses)."""
    if os.name != "nt":
        return None
    try:
        k32 = ctypes.windll.kernel32
        k32.GetTickCount64.restype = ctypes.c_uint64
        uptime_ms = int(k32.GetTickCount64())
        return time.time() - (uptime_ms / 1000.0)
    except Exception:
        return None


def clear_stale_manual_quit_before_boot(manual_flag: str, boot_ts: float | None) -> bool:
    """Deletes manual_quit.flag if it was written before the current Windows boot, ensuring boot auto-start."""
    if not boot_ts or not os.path.exists(manual_flag):
        return False
    try:
        mtime = os.path.getmtime(manual_flag)
        # Allow 2s clock jitter buffer around boot timestamp
        if mtime < (boot_ts - 2.0):
            os.remove(manual_flag)
            return True
    except OSError:
        pass
    return False


def guardian_step(
    data_dir: str,
    find_pids_fn=find_immersivedeck_pids,
    restore_taskbar_fn=restore_windows_taskbar,
    launch_fn=launch_immersivedeck,
    grace_sleep_fn=time.sleep,
    wait_pid_fn=wait_for_pid_exit,
    boot_time_fn=get_system_boot_timestamp,
    grace_seconds: float = 2.2,
) -> str:
    """Single deterministic supervision cycle for Cyberus Guardian."""
    manual_flag = os.path.join(data_dir, "manual_quit.flag")
    deploy_lock = os.path.join(data_dir, "deploying.lock")

    pids = find_pids_fn()
    if pids:
        # App is alive! Clear any stale manual_quit.flag from an earlier session, then sleep on kernel handle.
        if os.path.exists(manual_flag):
            try:
                os.remove(manual_flag)
            except OSError:
                pass
        wait_pid_fn(pids[0])
        return "alive"

    # App is NOT running -> rescue Windows taskbar IMMEDIATELY (<10ms) so user is never stranded!
    restore_taskbar_fn()

    # If manual_quit.flag came from a PREVIOUS boot session, clear it so reboot ALWAYS auto-starts!
    clear_stale_manual_quit_before_boot(manual_flag, boot_time_fn() if boot_time_fn else None)

    # Honor explicit user tray quit ("退出 ImmersiveDeck") only for the remainder of the CURRENT boot session
    if os.path.exists(manual_flag):
        grace_sleep_fn(1.5)
        return "manual_quit_paused"

    # Honor active hot-deploy lock (<20s old) so Copy-Item never hits a file lock
    if os.path.exists(deploy_lock):
        try:
            if (time.time() - os.path.getmtime(deploy_lock)) < 20.0:
                grace_sleep_fn(1.2)
                return "deploy_wait"
        except OSError:
            pass

    # Brief grace window (2.2s) so normal hot-deploy scripts finish Copy-Item cleanly
    grace_sleep_fn(grace_seconds)

    # Re-check after grace window in case hot-deploy or user already started it
    if find_pids_fn():
        return "recovered_during_grace"
    if os.path.exists(manual_flag):
        return "manual_quit_paused"

    ok = launch_fn()
    if not ok:
        # Ensure taskbar stays visible if launch failed
        restore_taskbar_fn()
        return "launch_failed"
    return "respawned"


def acquire_single_instance_mutex():
    if os.name != "nt":
        return 1
    k32 = ctypes.windll.kernel32
    h_mutex = k32.CreateMutexW(None, True, "Local\\ImmersiveDeck_Guardian_v1")
    if not h_mutex:
        return None
    if k32.GetLastError() == ERROR_ALREADY_EXISTS:
        k32.CloseHandle(h_mutex)
        return None
    return h_mutex


def main() -> None:
    mutex = acquire_single_instance_mutex()
    if not mutex:
        return
    data_dir = default_data_dir()
    os.makedirs(data_dir, exist_ok=True)
    exe_path = resolve_deck_exe()
    while True:
        try:
            guardian_step(
                data_dir=data_dir,
                launch_fn=lambda: launch_immersivedeck(exe_path),
            )
        except Exception:
            time.sleep(2.0)


if __name__ == "__main__":
    main()
