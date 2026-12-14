# The APK profile's parse (nix/apk-profile.nix), EVALUATED: what it reads, and what it refuses.
# A failed fact fails evaluation with its name; the derivation is the witness.
#
#   nix build .#checks.<system>.apk-profile
{ nixpkgs, system }:
let
  pkgs = nixpkgs.legacyPackages.${system};
  parse = import ./apk-profile.nix { inherit (nixpkgs) lib; };
  profile = text: builtins.toFile "profile.toml" text;
  refused = text: !(builtins.tryEval (builtins.deepSeq (parse (profile text)) true)).success;
  full = parse ./apk-profile-test/full.toml;
  empty = parse (profile "");
  facts = {
    "an empty profile is silent on every field" =
      empty == { box = null; package = null; icon = null; label = null; };
    "a full profile reads each field, its icon from beside it" =
      full.box == { host = "box.example.test"; sender = "100000000000"; }
      && full.package == "test.example.app"
      && full.label == "Example Todos"
      && builtins.pathExists full.icon;
    "a box with no sender sends no push" =
      (parse (profile ''box = "box.example.test"'')).box == { host = "box.example.test"; sender = null; };
    "an unknown field is refused" = refused ''colour = "red"'';
    "a sender without its box is refused" = refused ''sender = "100000000000"'';
    "a package of one word is refused" = refused ''package = "suzatary"'';
    "a package in capitals is refused" = refused ''package = "Com.Example.App"'';
    "an icon in a directory is refused" = refused ''icon = "../icon.png"'';
    "an icon that is not beside the profile is refused" = refused ''icon = "missing.png"'';
    "a label with markup is refused" = refused ''label = "<b>Todos</b>"'';
  };
  failed = builtins.attrNames (pkgs.lib.filterAttrs (_: held: !held) facts);
in
assert pkgs.lib.assertMsg (failed == [ ]) "apk profile: ${builtins.concatStringsSep "; " failed}";
pkgs.runCommand "apk-profile-check" { } "touch $out"
