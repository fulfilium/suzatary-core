//! Mail-in's conformance suite over the mbsync puller behind a fake far end (a shell script
//! answering its command line), read back from the maildir on disk.

use std::path::{Path, PathBuf};

use suzatary_connect::conformance::puller::{Rig, check};
use suzatary_io_mail::pullers::Mbsync;
use suzatary_mail::mail::fault::Fault;
use suzatary_mail::mail::mailroom::Server;

fn since() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 10, 1).expect("a date")
}

fn arrivals() -> Vec<Vec<Vec<u8>>> {
    let message = |id: &str, body: &str| {
        format!(
            "Message-ID: <{id}@example.test>\r\nDate: Mon, 05 Oct 2026 10:00:00 +0000\r\n\
             Subject: {id}\r\n\r\n{body}\r\n"
        )
        .into_bytes()
    };
    vec![
        vec![message("one", "The lease renews."), message("two", "")],
        vec![],
        vec![message("three", "A line.\r\n\r\nAnd one after a blank.")],
    ]
}

/// Every file under the maildir leaf `leaf`'s `new/` and `cur/`.
fn landed(leaf: &Path) -> Vec<Vec<u8>> {
    ["new", "cur"]
        .iter()
        .flat_map(|half| read(&leaf.join(half)))
        .collect()
}

/// Every file in `dir`, none when it is not there.
fn read(dir: &Path) -> Vec<Vec<u8>> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|file| std::fs::read(file.path()).expect("a message"))
        .collect()
}

/// The far end as a directory, one file per message in the order it arrived; a server that
/// cannot be reached has none.
fn serve(far: &Path, server: &Server) {
    let _ = std::fs::remove_dir_all(far);
    match server {
        Server::Holding(messages) => {
            std::fs::create_dir_all(far).expect("the far end");
            for (at, message) in messages.iter().enumerate() {
                std::fs::write(far.join(format!("{at:04}")), message).expect("a message");
            }
        }
        Server::Unreachable => {}
    }
}

/// Copies each message of the far end `far` the maildir leaf `leaf` lacks into its `half`.
fn copying(far: &Path, leaf: &str, half: &str) -> String {
    format!(
        r#"[ -d '{far}' ] || {{ echo "cannot reach the server" >&2; exit 1; }}
mkdir -p "{leaf}/new" "{leaf}/cur" "{leaf}/tmp"
for f in '{far}'/*; do
  [ -e "$f" ] || continue
  n=$(basename "$f")
  [ -e "{leaf}/new/$n" ] || [ -e "{leaf}/cur/$n" ] || {{ cp "$f" "{leaf}/tmp/$n" && mv "{leaf}/tmp/$n" "{leaf}/{half}/$n"; }}
done
echo synced"#,
        far = far.display()
    )
}

/// mbsync's command line, `-c <config> <channel>`, reading the far end and the maildir leaf
/// from the config; anything else exits 99.
struct Bridge(tempfile::TempDir, PathBuf);

impl Bridge {
    fn new() -> Self {
        let dir = suzatary_testkit::scratch("puller-port");
        std::fs::write(
            dir.path().join("mbsyncrc"),
            format!(
                "Channel ada\nNear {}\n",
                dir.path().join("Mail/ada/Inbox").display()
            ),
        )
        .expect("the config");
        let far = dir.path().join("far");
        let program = suzatary_testkit::fake_program(
            dir.path(),
            "mbsync",
            &format!(
                "#!/bin/sh\n[ \"$1\" = -c ] && [ $# -eq 3 ] || {{ echo \"refused: $*\" >&2; exit 99; }}\n\
                 grep -qx \"Channel $3\" \"$2\" || {{ echo \"no channel $3\" >&2; exit 98; }}\n\
                 near=$(sed -n 's/^Near //p' \"$2\")\n{}\n",
                copying(&far, "$near", "new")
            ),
        );
        Self(dir, program)
    }

    fn puller(&self) -> Mbsync {
        Mbsync {
            program: self.1.clone(),
            config: self.0.path().join("mbsyncrc"),
            channel: "ada".to_owned(),
        }
    }
}

impl Rig for Bridge {
    type Puller = Mbsync;

    const UNREACHABLE: Fault = Fault::Unclassified;

    fn holding(&self, messages: &[Vec<u8>]) -> Mbsync {
        serve(
            &self.0.path().join("far"),
            &Server::Holding(messages.to_vec()),
        );
        self.puller()
    }

    fn unreachable(&self) -> Mbsync {
        serve(&self.0.path().join("far"), &Server::Unreachable);
        self.puller()
    }

    fn landed(&self) -> Vec<Vec<u8>> {
        landed(&self.0.path().join("Mail/ada/Inbox"))
    }
}

#[test]
fn mbsync_keeps_every_law_behind_a_fake_bridge() {
    assert_eq!(check(&Bridge::new(), since(), &arrivals()), Ok(()));
}
