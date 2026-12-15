{
  description = "A secretary's user repository: the data a Suzatary deployment keeps, and the app it runs";

  # The app, followed by branch; every deploy is a commit moving the lock (the
  # app's scripts/deploy.sh). A git input, not github:, because a deploy pins a
  # branch at a revision.
  #
  # The placeholder address answers nothing; name the https URL you fetch the app
  # from: `sed -i "s|https://example.invalid/suzatary-core|<that URL>|" flake.nix`.
  inputs.suzatary.url = "git+https://example.invalid/suzatary-core?ref=master";

  # The one output is your APK, and only when `profile/apk.toml` is committed: with no profile
  # there is no output and no generic APK in its place. Evaluating an output copies this whole
  # repository, data and all, into the Nix store, which every user of a machine can read. So
  # `.github/workflows/apk.yml` builds it, on a runner that is thrown away, and nothing on your box
  # evaluates this flake: `./suzatary` reads the lock alone.
  outputs =
    { suzatary, ... }:
    let
      profile = ./profile/apk.toml;
    in
    {
      packages =
        if builtins.pathExists profile then
          builtins.mapAttrs (_: app: { apk = app.apk { inherit profile; }; }) suzatary.lib
        else
          { };
    };
}
