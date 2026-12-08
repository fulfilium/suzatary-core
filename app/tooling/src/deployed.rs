//! The app the box runs.

use crate::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The deployed `suzatary`, as the `scripts` directory's `app-bin.sh --deployed` finds it.
pub(crate) fn app(scripts: &Path) -> Result<PathBuf, Error> {
    let app_bin = scripts.join("app-bin.sh");
    let out = Command::new(&app_bin)
        .arg("--deployed")
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| Error::Unrun(format!("{} did not run: {e}", app_bin.display())))?;
    let dir = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if !out.status.success() || dir.is_empty() {
        return Err(Error::Unrun(
            "there is no deployed app to read with (scripts/deploy.sh <rev> first)".into(),
        ));
    }
    Ok(Path::new(&dir).join("bin/suzatary"))
}
