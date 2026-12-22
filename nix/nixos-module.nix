# Suzatary's background jobs, declared.
#
# ⚠️ `~/.config/systemd/user/` takes precedence over the `/etc/systemd/user/` units written here,
# and a rebuild reporting success is no evidence a unit changed. Check what runs:
#
#   systemctl --user show -p FragmentPath suzatary-triage.timer
#
# It must be under /etc/systemd/user.
#
# The units run the app the user repository's flake.lock names (`userRepo`); a deploy is a
# commit that moves the lock (scripts/deploy.sh). So nothing here names a build of the app:
# nix/module-check.nix fails on a host whose system closure holds one.
{ config, lib, pkgs, ... }:

let
  cfg = config.services.suzatary;

  unitFiles = import ./units.nix {
    inherit pkgs;
    settings = cfg;
    host = {
      nix = config.nix.package;
      systemd = config.systemd.package;
      tailscale = config.services.tailscale.package;
      # What NixOS gives every unit: the locale archive and the zone files.
      environment = config.systemd.globalEnvironment;
    };
  };
in
{
  imports = [ ./options.nix ];

  options.services.suzatary.units = lib.mkOption {
    type = lib.types.attrsOf (lib.types.attrsOf (lib.types.attrsOf lib.types.anything));
    internal = true;
    description = "The user units as data (nix/units.nix), which this module prints.";
  };

  config = lib.mkMerge [
    {
      services.suzatary.rootsDir =
        lib.mkOptionDefault "${config.users.users.${cfg.user}.home}/.local/state/suzatary/roots";
    }
    (lib.mkIf cfg.enable {
      # User units inherit the user's keyring/GPG/pass environment, and a user manager exists at
      # boot only if the user lingers.
      users.users.${cfg.user}.linger = true;

      boot.kernel.sysctl = lib.mkIf cfg.web.unprivilegedPorts {
        "net.ipv4.ip_unprivileged_port_start" = lib.mkDefault 443;
      };

      # Minted by ROOT (tailscale's socket is root's) and handed to the user, whose web unit is
      # restarted because the server does not reload the files; `tailscale cert` returns the cached
      # certificate until renewal is due, so weekly is a check, not a fetch.
      systemd.services.suzatary-tls = lib.mkIf (cfg.web.tlsDomain != null) {
        description = "Suzatary: mint or renew the tailnet TLS certificate for the web app";
        after = [ "tailscaled.service" "network-online.target" ];
        wants = [ "tailscaled.service" "network-online.target" ];
        serviceConfig.Type = "oneshot";
        path = [ config.services.tailscale.package pkgs.coreutils pkgs.systemd ];
        script = ''
          set -euo pipefail
          install -d -m 700 -o ${cfg.user} "${cfg.web.tlsDir}"
          tailscale cert --cert-file "${cfg.web.tlsDir}/cert.pem" --key-file "${cfg.web.tlsDir}/key.pem" "${cfg.web.tlsDomain}"
          chown ${cfg.user} "${cfg.web.tlsDir}/cert.pem" "${cfg.web.tlsDir}/key.pem"
          chmod 600 "${cfg.web.tlsDir}/key.pem"
          systemctl --machine=${cfg.user}@.host --user restart suzatary-web.service || true
        '';
      };

      systemd.timers.suzatary-tls = lib.mkIf (cfg.web.tlsDomain != null) {
        description = "Weekly renewal check of the web app's tailnet certificate";
        wantedBy = [ "timers.target" ];
        timerConfig = {
          OnCalendar = "weekly";
          Persistent = true;
          RandomizedDelaySec = "1h";
        };
      };

      # System-wide too: the git credential helper runs wherever git runs, a login shell's
      # `git push` outside `nix develop` included.
      environment.systemPackages = with pkgs; [ secretspec pass gnupg notmuch ];

      # The user manager hands its units the cpu controller and, with this, the io one, which the
      # slices' weights need; without a controller a weight is ignored.
      systemd.services."user@".serviceConfig.Delegate = "io";

      # Nix builds run under the daemon, outside any user's slice: they are the box's own work too.
      systemd.services.nix-daemon.serviceConfig = {
        CPUWeight = lib.mkDefault 10;
        IOWeight = lib.mkDefault 10;
      };

      services.suzatary.units = unitFiles.units;

      # NixOS does not act on [Install]: `wantedBy` makes the links, from the same data.
      systemd.user.units = lib.mapAttrs (_: unit: {
        text = unitFiles.print unit;
        wantedBy = unit.Install.WantedBy or [ ];
      }) cfg.units;
    })
  ];
}
