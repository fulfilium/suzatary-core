# An APK PROFILE: what one person's Android portal is built with, read from a
# TOML file and refused at evaluation when it is not one. The generic profile
# (android/profile/generic.toml) names the public app's package and nothing else.
#
#   box     = "<name>.<tailnet>.ts.net"  the box the portal opens, asked at
#                                        first launch when absent
#   sender  = "<digits>"                 that box's Firebase project number;
#                                        absent, the portal registers for no push
#   package = "com.example.app"          the application id the APK installs as
#   icon    = "icon.png"                 a PNG beside the profile, the launcher icon
#   label   = "Name"                     the name under the launcher icon
#
# The result is { box; package; icon; label; }. `box` is a sum: null for the generic APK, or
# { host; sender; } with sender null for a box that sends no push. The other three are null
# where the profile is silent, and nix/apk.nix then keeps the generic APK's own.
{ lib }:
file:
let
  raw = builtins.fromTOML (builtins.readFile file);
  fields = [ "box" "sender" "package" "icon" "label" ];
  unknown = lib.subtractLists fields (builtins.attrNames raw);
  label = "[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?";
  isHost =
    text:
    builtins.isString text
    && builtins.stringLength text <= 253
    && builtins.match "${label}(\\.${label})+" text != null;
  isSender = text: builtins.isString text && builtins.match "[0-9]{1,20}" text != null;
  isPackage =
    text:
    builtins.isString text
    && builtins.stringLength text <= 128
    && builtins.match "[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)+" text != null;
  # A file beside the profile, named without a directory: it is read from the store path the profile is in.
  isIcon = text: builtins.isString text && builtins.match "[A-Za-z0-9_-]+\\.png" text != null;
  isLabel = text: builtins.isString text && builtins.match "[A-Za-z0-9][A-Za-z0-9 .-]{0,29}" text != null;
  # A path profile keeps its place in the tree; a string one (a person's, by `SUZATARY_APK_PROFILE`) is an absolute path.
  beside =
    if builtins.isPath file then
      builtins.dirOf file
    else
      /. + builtins.unsafeDiscardStringContext (builtins.dirOf file);
  iconPath = beside + "/${raw.icon}";
  refuse = why: throw "the APK profile ${toString file}: ${why}";
in
if unknown != [ ] then
  refuse "${lib.concatStringsSep ", " unknown} is no field; the fields are ${lib.concatStringsSep ", " fields}"
else if raw ? box && !(isHost raw.box) then
  refuse "box is a DNS name in lower case, at most 253 characters, with no scheme, port or path"
else if raw ? sender && !(raw ? box) then
  refuse "a sender is its box's Firebase project, so it needs the box"
else if raw ? sender && !(isSender raw.sender) then
  refuse "sender is the Firebase project's number, 1 to 20 digits, as a string"
else if raw ? package && !(isPackage raw.package) then
  refuse "package is an application id: lower-case words joined by dots, at least two"
else if raw ? icon && !(isIcon raw.icon) then
  refuse "icon is the name of a PNG file beside the profile, with no directory"
else if raw ? icon && !(builtins.pathExists iconPath) then
  refuse "icon ${raw.icon} is not beside the profile"
else if raw ? label && !(isLabel raw.label) then
  refuse "label is 1 to 30 letters, digits, spaces, dots and hyphens, starting with a letter or digit"
else
  {
    box =
      if raw ? box then { host = raw.box; sender = raw.sender or null; } else null;
    package = raw.package or null;
    icon = if raw ? icon then iconPath else null;
    label = raw.label or null;
  }
