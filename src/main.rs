#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-flatpak — sandbox inventory CLI.
//!
//! Usage:
//!   sigmaos-flatpak list              # installed apps
//!   sigmaos-flatpak perms <app-id>    # permissions summary + risks
//!   sigmaos-flatpak risky             # apps with risky permissions
//!   sigmaos-flatpak overrides <app>   # overrides
//!   sigmaos-flatpak available         # flatpak presence check

use flatpak_sandbox_management as lib;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("list");
    if !lib::available() && cmd != "available" {
        eprintln!("flatpak not installed");
        return ExitCode::FAILURE;
    }
    match cmd {
        "available" => {
            if lib::available() {
                println!("flatpak available");
                ExitCode::SUCCESS
            } else {
                println!("flatpak missing");
                ExitCode::FAILURE
            }
        }
        "list" => {
            let apps = lib::installed();
            for a in &apps {
                println!("{:<45} {:<10} {}", a.app, a.branch, a.version);
            }
            println!("# {} app(s)", apps.len());
            ExitCode::SUCCESS
        }
        "perms" => {
            if args.len() < 3 {
                return ExitCode::from(2);
            }
            match lib::app_permissions(&args[2]) {
                Some(p) => {
                    println!("sockets:      {}", p.sockets.join(", "));
                    println!("devices:      {}", p.devices.join(", "));
                    println!("filesystems:  {}", p.filesystems.join(", "));
                    println!("system-bus:   {}", p.system_bus.len());
                    println!("session-bus:  {}", p.session_bus.len());
                    let risks = lib::permission_risks(&p);
                    if risks.is_empty() {
                        println!("risks:        none");
                    } else {
                        for r in &risks {
                            println!("risk:         {r}");
                        }
                    }
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("cannot get permissions for {}", args[2]);
                    ExitCode::FAILURE
                }
            }
        }
        "risky" => {
            let apps = lib::installed();
            let mut risky_count = 0;
            for a in &apps {
                if let Some(p) = lib::app_permissions(&a.app) {
                    let risks = lib::permission_risks(&p);
                    if !risks.is_empty() {
                        risky_count += 1;
                        println!("{}: {}", a.app, risks.join(", "));
                    }
                }
            }
            println!("# {risky_count} app(s) with risky permissions");
            ExitCode::SUCCESS
        }
        "overrides" => {
            if args.len() < 3 {
                return ExitCode::from(2);
            }
            let out = std::process::Command::new("flatpak")
                .args(["override", "--user", "--show", &args[2]])
                .output();
            match out {
                Ok(o) if o.status.success() => {
                    print!("{}", String::from_utf8_lossy(&o.stdout));
                    ExitCode::SUCCESS
                }
                _ => {
                    eprintln!("no overrides for {}", args[2]);
                    ExitCode::SUCCESS
                }
            }
        }
        _ => {
            eprintln!("usage: sigmaos-flatpak <list|perms|risky|overrides|available>");
            ExitCode::from(2)
        }
    }
}
