# What `box` may not do itself on a Linux that is not NixOS: the lines the person runs as root for
# the settings `cfg`. nix/nixos-module.nix does the same three things on NixOS.
{ lib }:
cfg:
let
  q = lib.escapeShellArg;
  cert = "${cfg.web.tlsDir}/cert.pem";
  key = "${cfg.web.tlsDir}/key.pem";
in
lib.concatMapStrings (line: line + "\n") (
  [ "sudo loginctl enable-linger ${q cfg.user}" ]
  ++ lib.optional (cfg.web.unprivilegedPorts && cfg.web.port < 1024)
    "echo net.ipv4.ip_unprivileged_port_start=${toString cfg.web.port} | sudo tee /etc/sysctl.d/50-suzatary.conf && sudo sysctl --system"
  ++ lib.optionals (cfg.web.tlsDomain != null) [
    "sudo install -d -m 700 -o ${q cfg.user} ${q cfg.web.tlsDir}"
    "sudo tailscale cert --cert-file ${q cert} --key-file ${q key} ${q cfg.web.tlsDomain}"
    "sudo chown ${q cfg.user} ${q cert} ${q key}"
  ]
)
