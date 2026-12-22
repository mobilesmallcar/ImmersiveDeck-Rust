use crate::sys_monitor::{friendly_app_name, is_protected_system_stem};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::Path;
use windows::core::PWSTR;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCPTABLE_OWNER_PID, MIB_UDPTABLE_OWNER_PID,
    TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

const AF_INET_U32: u32 = 2;
const AF_INET6_U32: u32 = 23;

#[repr(C)]
struct MibTcp6RowOwnerPid {
    local_addr: [u8; 16],
    local_scope_id: u32,
    local_port: u32,
    remote_addr: [u8; 16],
    remote_scope_id: u32,
    remote_port: u32,
    state: u32,
    owning_pid: u32,
}

#[repr(C)]
struct MibTcp6TableOwnerPid {
    num_entries: u32,
    table: [MibTcp6RowOwnerPid; 1],
}

#[repr(C)]
struct MibUdp6RowOwnerPid {
    local_addr: [u8; 16],
    local_scope_id: u32,
    local_port: u32,
    owning_pid: u32,
}

#[repr(C)]
struct MibUdp6TableOwnerPid {
    num_entries: u32,
    table: [MibUdp6RowOwnerPid; 1],
}

pub fn ipv6_from_bytes(raw: [u8; 16]) -> String {
    format!("[{}]", Ipv6Addr::from(raw))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortEntry {
    pub protocol: String,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_addr: String,
    pub remote_port: u16,
    pub state: String,
    pub pid: u32,
    pub process_name: String,
    pub display_name: String,
    pub can_kill: bool,
}

fn tcp_state_label(code: u32) -> &'static str {
    match code {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RCVD",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "OTHER",
    }
}

pub fn net_port_from_dword(raw: u32) -> u16 {
    u16::from_be((raw & 0xFFFF) as u16)
}

pub fn ipv4_from_dword(raw: u32) -> String {
    Ipv4Addr::from(raw.to_ne_bytes()).to_string()
}

fn query_pid_stem(pid: u32, cache: &mut HashMap<u32, String>) -> String {
    if let Some(s) = cache.get(&pid) {
        return s.clone();
    }
    let stem = if pid == 0 {
        "System Idle".to_string()
    } else if pid == 4 {
        "System".to_string()
    } else {
        unsafe {
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                .ok()
                .and_then(|h| {
                    let mut buf = [0u16; 512];
                    let mut len = buf.len() as u32;
                    let ok = QueryFullProcessImageNameW(
                        h,
                        PROCESS_NAME_WIN32,
                        PWSTR(buf.as_mut_ptr()),
                        &mut len,
                    )
                    .is_ok();
                    let _ = CloseHandle(h);
                    if ok && len > 0 {
                        let full = String::from_utf16_lossy(&buf[..len as usize]);
                        Path::new(&full)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .map(|s| s.to_string())
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| format!("PID {}", pid))
        }
    };
    cache.insert(pid, stem.clone());
    stem
}

/// Native Win32 (<2ms) enumeration of all IPv4 TCP/UDP ports & active connections with owner PID.
pub fn list_network_ports() -> Vec<PortEntry> {
    let mut out = Vec::new();
    let mut pid_cache: HashMap<u32, String> = HashMap::new();

    unsafe {
        // 1. TCP Table (LISTEN + ESTABLISHED)
        let mut size = 0u32;
        let _ = GetExtendedTcpTable(None, &mut size, false, AF_INET_U32, TCP_TABLE_OWNER_PID_ALL, 0);
        if size > 0 {
            let mut buf = vec![0u8; size as usize + 4096];
            let mut sz = buf.len() as u32;
            let rc = GetExtendedTcpTable(
                Some(buf.as_mut_ptr() as *mut _),
                &mut sz,
                false,
                AF_INET_U32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            );
            if rc == 0 {
                let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
                let count = table.dwNumEntries as usize;
                let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
                for r in rows {
                    let state = tcp_state_label(r.dwState);
                    if state != "LISTEN" && state != "ESTABLISHED" {
                        continue;
                    }
                    let pid = r.dwOwningPid;
                    let stem = query_pid_stem(pid, &mut pid_cache);
                    let display_name = friendly_app_name(&stem)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| stem.clone());
                    out.push(PortEntry {
                        protocol: "TCP".into(),
                        local_addr: ipv4_from_dword(r.dwLocalAddr),
                        local_port: net_port_from_dword(r.dwLocalPort),
                        remote_addr: if state == "LISTEN" {
                            "-".into()
                        } else {
                            ipv4_from_dword(r.dwRemoteAddr)
                        },
                        remote_port: if state == "LISTEN" {
                            0
                        } else {
                            net_port_from_dword(r.dwRemotePort)
                        },
                        state: state.into(),
                        pid,
                        can_kill: pid > 4 && !is_protected_system_stem(&stem),
                        process_name: stem,
                        display_name,
                    });
                }
            }
        }

        // 2. UDP Table (Listening sockets)
        let mut usize_bytes = 0u32;
        let _ = GetExtendedUdpTable(None, &mut usize_bytes, false, AF_INET_U32, UDP_TABLE_OWNER_PID, 0);
        if usize_bytes > 0 {
            let mut buf = vec![0u8; usize_bytes as usize + 4096];
            let mut sz = buf.len() as u32;
            let rc = GetExtendedUdpTable(
                Some(buf.as_mut_ptr() as *mut _),
                &mut sz,
                false,
                AF_INET_U32,
                UDP_TABLE_OWNER_PID,
                0,
            );
            if rc == 0 {
                let table = &*(buf.as_ptr() as *const MIB_UDPTABLE_OWNER_PID);
                let count = table.dwNumEntries as usize;
                let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
                for r in rows {
                    let port = net_port_from_dword(r.dwLocalPort);
                    if port == 0 {
                        continue;
                    }
                    let pid = r.dwOwningPid;
                    let stem = query_pid_stem(pid, &mut pid_cache);
                    let display_name = friendly_app_name(&stem)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| stem.clone());
                    out.push(PortEntry {
                        protocol: "UDP".into(),
                        local_addr: ipv4_from_dword(r.dwLocalAddr),
                        local_port: port,
                        remote_addr: "*".into(),
                        remote_port: 0,
                        state: "UDP".into(),
                        pid,
                        can_kill: pid > 4 && !is_protected_system_stem(&stem),
                        process_name: stem,
                        display_name,
                    });
                }
            }
        }

        // 3. IPv6 TCP Table (Node / Vite / Python / Next.js `[::]:3000`, `[::1]:5173`, etc.)
        let mut size6 = 0u32;
        let _ = GetExtendedTcpTable(None, &mut size6, false, AF_INET6_U32, TCP_TABLE_OWNER_PID_ALL, 0);
        if size6 > 0 {
            let mut buf = vec![0u8; size6 as usize + 4096];
            let mut sz = buf.len() as u32;
            let rc = GetExtendedTcpTable(
                Some(buf.as_mut_ptr() as *mut _),
                &mut sz,
                false,
                AF_INET6_U32,
                TCP_TABLE_OWNER_PID_ALL,
                0,
            );
            if rc == 0 {
                let table = &*(buf.as_ptr() as *const MibTcp6TableOwnerPid);
                let count = table.num_entries as usize;
                let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
                for r in rows {
                    let state = tcp_state_label(r.state);
                    if state != "LISTEN" && state != "ESTABLISHED" {
                        continue;
                    }
                    let pid = r.owning_pid;
                    let stem = query_pid_stem(pid, &mut pid_cache);
                    let display_name = friendly_app_name(&stem)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| stem.clone());
                    out.push(PortEntry {
                        protocol: "TCP6".into(),
                        local_addr: ipv6_from_bytes(r.local_addr),
                        local_port: net_port_from_dword(r.local_port),
                        remote_addr: if state == "LISTEN" {
                            "-".into()
                        } else {
                            ipv6_from_bytes(r.remote_addr)
                        },
                        remote_port: if state == "LISTEN" {
                            0
                        } else {
                            net_port_from_dword(r.remote_port)
                        },
                        state: state.into(),
                        pid,
                        can_kill: pid > 4 && !is_protected_system_stem(&stem),
                        process_name: stem,
                        display_name,
                    });
                }
            }
        }

        // 4. IPv6 UDP Table
        let mut usize6 = 0u32;
        let _ = GetExtendedUdpTable(None, &mut usize6, false, AF_INET6_U32, UDP_TABLE_OWNER_PID, 0);
        if usize6 > 0 {
            let mut buf = vec![0u8; usize6 as usize + 4096];
            let mut sz = buf.len() as u32;
            let rc = GetExtendedUdpTable(
                Some(buf.as_mut_ptr() as *mut _),
                &mut sz,
                false,
                AF_INET6_U32,
                UDP_TABLE_OWNER_PID,
                0,
            );
            if rc == 0 {
                let table = &*(buf.as_ptr() as *const MibUdp6TableOwnerPid);
                let count = table.num_entries as usize;
                let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
                for r in rows {
                    let port = net_port_from_dword(r.local_port);
                    if port == 0 {
                        continue;
                    }
                    let pid = r.owning_pid;
                    let stem = query_pid_stem(pid, &mut pid_cache);
                    let display_name = friendly_app_name(&stem)
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| stem.clone());
                    out.push(PortEntry {
                        protocol: "UDP6".into(),
                        local_addr: ipv6_from_bytes(r.local_addr),
                        local_port: port,
                        remote_addr: "*".into(),
                        remote_port: 0,
                        state: "UDP".into(),
                        pid,
                        can_kill: pid > 4 && !is_protected_system_stem(&stem),
                        process_name: stem,
                        display_name,
                    });
                }
            }
        }
    }

    out.sort_by(|a, b| {
        let rank = |s: &str| match s {
            "LISTEN" => 0,
            "ESTABLISHED" => 1,
            _ => 2,
        };
        rank(&a.state)
            .cmp(&rank(&b.state))
            .then_with(|| a.local_port.cmp(&b.local_port))
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_network_byte_order_port_and_ipv4() {
        // Port 8080 = 0x1F90 -> network byte order low 16 bits = 0x901F
        assert_eq!(net_port_from_dword(0x0000_901F), 8080);
        // 127.0.0.1 in little-endian u32 = 0x0100007F
        assert_eq!(ipv4_from_dword(0x0100_007F), "127.0.0.1");
        let mut lo6 = [0u8; 16];
        lo6[15] = 1;
        assert_eq!(ipv6_from_bytes(lo6), "[::1]");
    }
}
