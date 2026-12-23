//! What this host lacks for the units to serve. It reads the host and changes nothing.

use std::path::Path;

use suzatary_io_local::whois::{Daemon, Tailscaled};
use suzatary_tooling::system::{NIXOS_MARKER, System};

/// Where logind keeps one file for each user who lingers.
const LINGERING: &str = "/var/lib/systemd/linger";

/// The first port a process without privileges may bind.
const UNPRIVILEGED_FROM: &str = "/proc/sys/net/ipv4/ip_unprivileged_port_start";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lingering {
    On,
    Off,
    Unread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Port {
    Open(u16),
    Privileged {
        port: u16,
        start: u16,
    },
    /// The unit's port or the kernel's first unprivileged one could not be read.
    Unread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Host {
    lingering: Lingering,
    port: Port,
    tailscale: Daemon,
}

/// Reads the host; `binds` is the port the web unit binds.
pub(super) fn print(binds: Option<u16>, tailscaled: &Path) {
    let lingering = std::env::var_os("USER").map_or(Lingering::Unread, |user| {
        match Path::new(LINGERING).join(user).try_exists() {
            Ok(true) => Lingering::On,
            Ok(false) => Lingering::Off,
            Err(_) => Lingering::Unread,
        }
    });
    let start = std::fs::read_to_string(UNPRIVILEGED_FROM)
        .ok()
        .and_then(|text| text.trim().parse::<u16>().ok());
    let port = match (binds, start) {
        (Some(port), Some(start)) if port >= start => Port::Open(port),
        (Some(port), Some(start)) => Port::Privileged { port, start },
        (None, _) | (_, None) => Port::Unread,
    };
    let host = Host {
        lingering,
        port,
        tailscale: Tailscaled::new(tailscaled).daemon(),
    };
    println!("\nhost");
    for line in lines(host, System::read(Path::new(NIXOS_MARKER))) {
        println!("  {line}");
    }
}

/// One line for each fact: a short one where it is in place, else what to run.
fn lines(host: Host, system: System) -> [String; 3] {
    let lingering = match (host.lingering, system) {
        (Lingering::On, _) => "on".to_owned(),
        (Lingering::Unread, _) => {
            "not read: check with loginctl show-user \"$USER\" --property=Linger".to_owned()
        }
        (Lingering::Off, System::NixOs) => "off, so the units stop at logout: set \
             services.suzatary.enable = true in the NixOS configuration, then run \
             nixos-rebuild switch"
            .to_owned(),
        (Lingering::Off, System::Other) => "off, so the units stop at logout: run \
             sudo loginctl enable-linger \"$USER\""
            .to_owned(),
    };
    let port = match (host.port, system) {
        (Port::Open(port), _) => format!("{port} is open to the units"),
        (Port::Unread, _) => "not read".to_owned(),
        (Port::Privileged { port, start }, System::NixOs) => format!(
            "{port} is below {start}, the first port a unit may bind: set \
             services.suzatary.web.unprivilegedPorts = true in the NixOS configuration, then \
             run nixos-rebuild switch"
        ),
        (Port::Privileged { port, start }, System::Other) => format!(
            "{port} is below {start}, the first port a unit may bind: run \
             nix run --refresh git+<app>#box -- install --system"
        ),
    };
    let tailscale = match (host.tailscale, system) {
        (Daemon::Running, _) => "running",
        (Daemon::Down, _) => "not up: run sudo tailscale up",
        (Daemon::Silent, System::NixOs) => {
            "does not answer: set services.tailscale.enable = true in the NixOS configuration, \
             run nixos-rebuild switch, then sudo tailscale up"
        }
        (Daemon::Silent, System::Other) => {
            "does not answer: install it (https://tailscale.com/download/linux), then run \
             sudo tailscale up"
        }
    };
    [
        format!("linger    {lingering}"),
        format!("port      {port}"),
        format!("tailscale {tailscale}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_missing_thing_says_what_this_system_runs() {
        let missing = Host {
            lingering: Lingering::Off,
            port: Port::Privileged {
                port: 443,
                start: 1024,
            },
            tailscale: Daemon::Silent,
        };
        let [linger, port, tailscale] = lines(missing, System::Other);
        assert!(linger.contains("sudo loginctl enable-linger"), "{linger}");
        assert!(port.contains("box -- install --system"), "{port}");
        assert!(tailscale.contains("sudo tailscale up"), "{tailscale}");
        for line in lines(missing, System::NixOs) {
            assert!(line.contains("NixOS configuration"), "{line}");
            assert!(line.contains("nixos-rebuild switch"), "{line}");
        }
        let there = Host {
            lingering: Lingering::On,
            port: Port::Open(443),
            tailscale: Daemon::Running,
        };
        assert_eq!(
            lines(there, System::Other),
            [
                "linger    on",
                "port      443 is open to the units",
                "tailscale running",
            ]
        );
    }
}
