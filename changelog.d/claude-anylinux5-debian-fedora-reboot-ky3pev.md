### Fixed

- `nix run <app>#box -- install --system` works with a Nix from the distribution's own
  packages, as on Debian and Fedora.
- `uninstall` removes the units' garbage collection roots, so a collection can take the
  application.
- `box` needs the `nix` command alone. On Fedora, whose `nix-daemon` package brings no `nix-env` and no `nix-instantiate`, `install` wrote a broken settings file and stopped.
- On a system with SELinux, as Fedora, `install --system` labels what systemd reads and runs from
  the Nix store. Before, systemd was denied the units, the drop-ins and the sysctl setting.
- `AGENT.md` section 1 gives the install commands for Debian and Fedora.
