#![forbid(unsafe_code)]
//! SigmaOS-flatpak-sandbox-management — sandbox inventory & audit.
//!
//! Wraps flatpak CLI: list installed refs, permissions summary,
//! overrides audit, and sandbox feature detection (seccomp,
//! network, filesystem access).

use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct FlatpakRef {
    pub app: String, // org.app.Id
    pub arch: String,
    pub branch: String,
    pub installation: String, // user/system
    pub version: String,
    pub runtime: Option<String>,
    pub sdk: Option<String>,
    pub commit: String,
    pub subject: String,
    pub date: String,
}

/// Parse `flatpak list --columns=application,arch,branch,installation,version,runtime,sdk,commit,subject,date --app`
/// Output is tab-separated.
pub fn parse_list(text: &str) -> Vec<FlatpakRef> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            if f.len() < 9 {
                return None;
            }
            Some(FlatpakRef {
                app: f[0].to_string(),
                arch: f[1].to_string(),
                branch: f[2].to_string(),
                installation: f[3].to_string(),
                version: f[4].to_string(),
                runtime: if f[5].is_empty() {
                    None
                } else {
                    Some(f[5].to_string())
                },
                sdk: if f[6].is_empty() {
                    None
                } else {
                    Some(f[6].to_string())
                },
                commit: f[7].to_string(),
                subject: f[8].to_string(),
                date: f.get(9).unwrap_or(&"").to_string(),
            })
        })
        .collect()
}

/// Parse `flatpak info --show-permissions` output.
/// Sections: [Context], [Session Bus Policy], [System Bus Policy], [Filesystems], [Environment]
#[derive(Debug, Clone, Default)]
pub struct Permissions {
    pub sockets: Vec<String>,
    pub devices: Vec<String>,
    pub filesystems: Vec<String>,
    pub system_bus: Vec<String>,
    pub session_bus: Vec<String>,
    pub environment: Vec<String>,
    pub persistent: Vec<String>,
}

pub fn parse_permissions(text: &str) -> Permissions {
    let mut p = Permissions::default();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }
        if section == "Filesystems" && !line.contains('=') {
            p.filesystems = line
                .split(';')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty() && s != "!")
                .collect();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let val = v.trim().to_string();
        if val.is_empty() || val == "!" {
            continue;
        }
        match section.as_str() {
            "Context" => {
                if k == "sockets" {
                    p.sockets = val
                        .split(';')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                } else if k == "devices" {
                    p.devices = val
                        .split(';')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                } else if k == "filesystems" {
                    p.filesystems = val
                        .split(';')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
            }
            "Filesystems" => {
                p.filesystems = val
                    .split(';')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "System Bus Policy" => {
                p.system_bus.push(format!("{k}={val}"));
            }
            "Session Bus Policy" => {
                p.session_bus.push(format!("{k}={val}"));
            }
            "Environment" => {
                p.environment.push(format!("{k}={val}"));
            }
            "Persistent" => {
                p.persistent = val
                    .split(';')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            _ => {}
        }
    }
    p
}

/// Risky permissions heuristic.
pub fn permission_risks(p: &Permissions) -> Vec<String> {
    let mut out = Vec::new();
    if p.sockets.iter().any(|s| s == "network") {
        out.push("network access".into());
    }
    if p.devices.iter().any(|d| d == "all") {
        out.push("all devices".into());
    }
    if p.filesystems
        .iter()
        .any(|f| f == "host" || f == "host-os" || f == "host-etc")
    {
        out.push("host filesystem access".into());
    }
    if p.system_bus
        .iter()
        .any(|s| s.contains("own") || s.contains("modify") || s.contains("manage"))
    {
        out.push("privileged system bus policy".into());
    }
    out
}

/// Parse `flatpak override --show` output.
pub fn parse_overrides(text: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if (line.starts_with('[') && line.ends_with(']'))
            || (line.ends_with(':') && !line.contains('='))
        {
            section = line
                .trim_matches(|c| c == '[' || c == ']')
                .trim_end_matches(':')
                .to_string();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            out.entry(section.clone())
                .or_default()
                .push(format!("{}={}", k.trim(), v.trim()));
        }
    }
    out
}

/// List installed flatpaks.
pub fn installed() -> Vec<FlatpakRef> {
    std::process::Command::new("flatpak")
        .args(["list", "--app", "--columns=application,arch,branch,installation,version,runtime,sdk,commit,subject,date"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| parse_list(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

/// Is flatpak available?
pub fn available() -> bool {
    std::process::Command::new("flatpak")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// App permissions via flatpak info.
pub fn app_permissions(app: &str) -> Option<Permissions> {
    std::process::Command::new("flatpak")
        .args(["info", "--show-permissions", app])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| parse_permissions(&String::from_utf8_lossy(&o.stdout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_list_row_t() {
        let t = "org.foo.Bar\tx86_64\tstable\tuser\t1.2.3\torg.gnome.Platform\t\tabc123\tBar app\t2024-01-01\n";
        let v = parse_list(t);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].app, "org.foo.Bar");
        assert_eq!(v[0].runtime.as_deref(), Some("org.gnome.Platform"));
        assert!(v[0].sdk.is_none());
    }

    #[test]
    fn parse_permissions_sections_t() {
        let t = "[Context]\nsockets=x11;wayland;pulseaudio;network;\ndevices=dri;\n\n[Filesystems]\nhost;xdg-download;\n\n[Environment]\nFOO=bar\n";
        let p = parse_permissions(t);
        assert!(p.sockets.contains(&"network".to_string()));
        assert!(p.filesystems.contains(&"host".to_string()));
        assert!(p.environment.iter().any(|e| e == "FOO=bar"));
        let risks = permission_risks(&p);
        assert!(risks.iter().any(|r| r.contains("network")));
        assert!(risks.iter().any(|r| r.contains("host filesystem")));
    }

    #[test]
    fn parse_overrides_t() {
        let t = "[Context]\nsockets=x11;\n\n[Session Bus Policy]\norg.freedesktop.Flatpak=talk\n";
        let o = parse_overrides(t);
        assert_eq!(o.len(), 2);
    }
}
