//! Usable LAN/Wi-Fi network adapters (name + IPv4) for `-bind` pinning.

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterface {
    pub name: String,
    pub ip: String,
}

pub fn list() -> Vec<NetworkInterface> {
    sys::list()
}

/// Trust boundary: only pass valid IPv4 literals to UxPlay's `-bind` flag.
pub fn bind_arg(saved: Option<&str>) -> Option<&str> {
    saved
        .map(str::trim)
        .filter(|s| s.parse::<std::net::Ipv4Addr>().is_ok())
}

#[cfg(unix)]
mod sys {
    use super::NetworkInterface;
    use std::net::Ipv4Addr;

    pub fn list() -> Vec<NetworkInterface> {
        let mut out = Vec::new();
        let mut head: *mut libc::ifaddrs = std::ptr::null_mut();
        if unsafe { libc::getifaddrs(&mut head) } != 0 {
            return out;
        }
        let mut cur = head;
        while !cur.is_null() {
            let ifa = unsafe { &*cur };
            cur = ifa.ifa_next;
            if ifa.ifa_addr.is_null() {
                continue;
            }
            if unsafe { (*ifa.ifa_addr).sa_family } != libc::AF_INET as libc::sa_family_t {
                continue;
            }
            let f = ifa.ifa_flags as i32;
            if f & libc::IFF_UP == 0
                || f & libc::IFF_LOOPBACK != 0
                || f & libc::IFF_POINTOPOINT != 0
            {
                continue;
            }
            let sin = unsafe { &*(ifa.ifa_addr as *const libc::sockaddr_in) };
            let ip = Ipv4Addr::from(sin.sin_addr.s_addr.to_ne_bytes());
            if ip.is_unspecified() {
                continue;
            }
            let name = unsafe { std::ffi::CStr::from_ptr(ifa.ifa_name) }
                .to_string_lossy()
                .into_owned();
            if out.iter().any(|i: &NetworkInterface| i.name == name) {
                continue;
            }
            out.push(NetworkInterface {
                name,
                ip: ip.to_string(),
            });
        }
        unsafe { libc::freeifaddrs(head) };
        out
    }
}

#[cfg(windows)]
mod sys {
    use super::NetworkInterface;
    use std::net::Ipv4Addr;
    use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, ERROR_SUCCESS};
    use windows::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_MULTICAST, IF_TYPE_SOFTWARE_LOOPBACK, IF_TYPE_TUNNEL,
        IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    pub fn list() -> Vec<NetworkInterface> {
        let mut out = Vec::new();
        let mut buf: Vec<u64> = vec![0; 4096];
        let mut size = (buf.len() * 8) as u32;
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut filled = false;
        for _ in 0..3 {
            let rc = unsafe {
                GetAdaptersAddresses(
                    AF_INET.0 as u32,
                    flags,
                    None,
                    Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                    &mut size,
                )
            };
            if rc == ERROR_SUCCESS.0 {
                filled = true;
                break;
            }
            if rc != ERROR_BUFFER_OVERFLOW.0 {
                return out;
            }
            buf = vec![0; (size as usize / 8) + 2];
            size = (buf.len() * 8) as u32;
        }
        if !filled {
            return out;
        }

        let mut ad = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !ad.is_null() {
            let a = unsafe { &*ad };
            ad = a.Next;
            if a.OperStatus != IfOperStatusUp {
                continue;
            }
            if a.IfType == IF_TYPE_SOFTWARE_LOOPBACK || a.IfType == IF_TYPE_TUNNEL {
                continue;
            }
            let mut ua = a.FirstUnicastAddress;
            while !ua.is_null() {
                let u = unsafe { &*ua };
                ua = u.Next;
                if u.Address.lpSockaddr.is_null() {
                    continue;
                }
                let sa = unsafe { &*(u.Address.lpSockaddr as *const SOCKADDR_IN) };
                if sa.sin_family != AF_INET {
                    continue;
                }
                let ip = Ipv4Addr::from(unsafe { sa.sin_addr.S_un.S_addr }.to_ne_bytes());
                if ip.is_unspecified() {
                    continue;
                }
                let name = if a.FriendlyName.is_null() {
                    String::new()
                } else {
                    unsafe { a.FriendlyName.to_string() }.unwrap_or_default()
                };
                out.push(NetworkInterface {
                    name,
                    ip: ip.to_string(),
                });
                break;
            }
        }
        out
    }
}

#[cfg(not(any(unix, windows)))]
mod sys {
    pub fn list() -> Vec<super::NetworkInterface> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_injected_flags_and_invalid_ips() {
        assert_eq!(bind_arg(Some("192.168.1.42")), Some("192.168.1.42"));
        assert_eq!(bind_arg(Some(" 10.0.0.5 ")), Some("10.0.0.5"));
        assert_eq!(bind_arg(Some("192.168.1.42 -d")), None);
        assert_eq!(bind_arg(Some("not-an-ip")), None);
        assert_eq!(bind_arg(None), None);
    }
}
