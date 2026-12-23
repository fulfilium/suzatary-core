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

      boot.kernel.sysctl = lib.mapAttrs (_: lib.mkDefault) unitFiles.root.sysctl;

      systemd.units = lib.mapAttrs (_: unit: {
        text = unitFiles.print unit;
        wantedBy = unit.Install.WantedBy or [ ];
      }) unitFiles.root.units;

      # System-wide too: the git credential helper runs wherever git runs, a login shell's
      # `git push` outside `nix develop` included.
      environment.systemPackages = with pkgs; [ secretspec pass gnupg notmuch ];

      systemd.services."user@".serviceConfig = unitFiles.root.dropIns."user@.service".Service;
      systemd.services.nix-daemon.serviceConfig =
        lib.mapAttrs (_: lib.mkDefault) unitFiles.root.dropIns."nix-daemon.service".Service;

      services.suzatary.units = unitFiles.units;

      # NixOS does not act on [Install]: `wantedBy` makes the links, from the same data.
      systemd.user.units = lib.mapAttrs (_: unit: {
        text = unitFiles.print unit;
        wantedBy = unit.Install.WantedBy or [ ];
      }) cfg.units;
    })
  ];
}
