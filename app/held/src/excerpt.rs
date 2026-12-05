//! What a log line may quote of a failure it did not write: an [`Excerpt`] is bounded, holds no
//! identity number, address, link credential or JWT, and prints as one line.

use std::fmt;
use std::sync::LazyLock;

use regex::Regex;

/// The most characters an excerpt keeps when its caller names no bound: enough for a failure's
/// last sentence, never a body.
pub(crate) const CHARS: usize = 500;

pub(crate) const ADDRESS: &str = "[address]";

/// Bounded, scrubbed words of a failure; [`fmt::Display`] prints them as one line, control
/// characters escaped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Excerpt(String);

/// What might be an IP address: dotted digits, or hex groups joined by colons, replaced only
/// where [`is_ip`] holds.
static IP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:\d{1,3}\.){3}\d{1,3}\b|(?:[0-9a-f]{0,4}:){2,7}[0-9a-f]{0,4}")
        .expect("a valid pattern")
});

fn is_ip(candidate: &str) -> bool {
    match candidate.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(_)) => true,
        // `e::e` parses, and is the tail of a Rust path far more often than an address.
        Ok(std::net::IpAddr::V6(_)) => {
            candidate.bytes().any(|b| b.is_ascii_digit())
                || candidate.split(':').filter(|g| !g.is_empty()).count() >= 3
        }
        Err(_) => false,
    }
}

impl Excerpt {
    /// The last `CHARS` characters of `text`, trimmed and scrubbed: where a failure says why.
    #[must_use]
    pub fn of(text: &str) -> Self {
        Self::tail(text, CHARS)
    }

    /// The last `most` characters of `text`, trimmed and scrubbed, `…` first when cut.
    #[must_use]
    pub fn tail(text: &str, most: usize) -> Self {
        let text = scrubbed(text.trim());
        let cut = text.chars().count().saturating_sub(most);
        Excerpt(if cut == 0 {
            text
        } else {
            std::iter::once('…').chain(text.chars().skip(cut)).collect()
        })
    }

    /// The first `most` characters of `text`, scrubbed, `…` last when cut.
    #[must_use]
    pub fn head(text: &str, most: usize) -> Self {
        let text = scrubbed(text);
        let mut kept = suzatary_base::spelling::shorten(&text, most).to_owned();
        if kept.len() < text.len() {
            kept.push('…');
        }
        Excerpt(kept)
    }

    /// The words, line breaks kept.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether it quotes `text`, as written or as scrubbed.
    #[must_use]
    pub fn quotes(&self, text: &str) -> bool {
        self.0.contains(Excerpt::of(text).as_str())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Display for Excerpt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for c in self.0.chars() {
            if c.is_control() {
                write!(f, "{}", c.escape_default())?;
            } else {
                write!(f, "{c}")?;
            }
        }
        Ok(())
    }
}

/// Scrubbed before it is cut, so a cut never leaves half an address to slip past the pattern.
fn scrubbed(text: &str) -> String {
    let text = crate::redact::redact(text);
    let text = crate::redact::unlink(text.as_str());
    let text = suzatary_address::replace_addresses(&text, ADDRESS);
    IP.replace_all(&text, |found: &regex::Captures<'_>| {
        // A dotted quad after a `/` is a product's version (`Chrome/154.0.0.0`), not a host.
        let versioned = text[..found.get(0).map_or(0, |m| m.start())].ends_with('/');
        if is_ip(&found[0]) && !versioned {
            ADDRESS.to_owned()
        } else {
            found[0].to_owned()
        }
    })
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// The attack: a subprocess's stderr or a client's error report, logged as an excerpt, quotes
    /// a mail's identity number or a key; the log line carries neither.
    #[test]
    fn an_excerpt_names_no_address_host_or_key() {
        let said = Excerpt::of(concat!(
            "send to owner@example.invalid failed: connect 100.64.0.103:993 refused; ",
            "fe80::1:2:3 unreachable; retry https://x.example/cb?access_token=abc123 ",
            "with eyJhbGciOi.eyJzdWIi.c2ln at 12:30; form SSN 123-45-6789 rejected"
        ));
        let shown = said.to_string();
        for gone in ["owner@", "100.64", "fe80", "abc123", "eyJhbGciOi", "6789"] {
            assert!(!shown.contains(gone), "{gone} in {shown}");
        }
        assert!(
            shown.contains("12:30"),
            "a clock is not an address: {shown}"
        );
        assert!(shown.contains(ADDRESS));
    }

    #[test]
    fn a_rust_path_is_not_an_address() {
        let said = "failed in core::excerpt and a::b, from fe80::1 and ::1 and ab:cd:ef::";
        let shown = Excerpt::of(said).to_string();
        assert!(
            shown.contains("core::excerpt") && shown.contains("a::b"),
            "{shown}"
        );
        for gone in ["fe80::1", " ::1", "ab:cd:ef::"] {
            assert!(!shown.contains(gone), "{gone} in {shown}");
        }
    }

    #[test]
    fn a_product_version_is_not_an_address() {
        let agent = "Mozilla/5.0 (X11) HeadlessChrome/154.0.0.0 Safari/537.36 from 10.1.2.3";
        let shown = Excerpt::of(agent).to_string();
        assert!(shown.contains("HeadlessChrome/154.0.0.0"), "{shown}");
        assert!(!shown.contains("10.1.2.3"), "{shown}");
    }

    /// The attack: an address written so that a model reads it and an ASCII pattern does not.
    #[test]
    fn an_address_written_in_any_script_or_spacing_is_hidden() {
        for written in [
            "josé@example.test",
            "ada@exämple.test",
            "ada\u{200b}@\u{200b}example.test",
            "ada @ example.test",
            "ada\u{ff20}example.test",
            "\"ada lovelace\"@example.test",
            "ada@[192.0.2.1]",
        ] {
            let shown = Excerpt::of(&format!("failed for {written} twice")).to_string();
            assert_eq!(shown, format!("failed for {ADDRESS} twice"), "{written}");
        }
    }

    #[test]
    fn a_long_failure_keeps_its_end_and_a_long_message_its_start() {
        let long = format!("{}the reason", "x".repeat(10_000));
        let tail = Excerpt::of(&long);
        assert!(tail.as_str().ends_with("the reason"));
        assert!(tail.as_str().starts_with('…'));
        assert_eq!(tail.as_str().chars().count(), CHARS + 1);
        let head = Excerpt::head(&format!("the start{}", "y".repeat(10_000)), 20);
        assert_eq!(head.as_str(), "the startyyyyyyyyyyy…");
        assert_eq!(Excerpt::of("  short\n").as_str(), "short");
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20_000))]
        /// The model client knows a lost session by its id in the CLI's stderr: the excerpt still
        /// quotes it.
        #[test]
        fn a_session_id_survives_the_scrub(id in prop_oneof![
            "[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}",
            "[0-9]{8}-[0-9]{4}-4[0-9]{3}-[89][0-9]{3}-[0-9]{12}",
        ]) {
            let said = Excerpt::of(&format!("Error: No conversation found with session ID: {id}"));
            prop_assert!(said.quotes(&id), "{}", said.as_str());
        }
    }

    proptest! {
        /// Whatever a child prints, the excerpt is bounded and prints as one line.
        #[test]
        fn an_excerpt_is_bounded_and_one_line(text in ".{0,2000}", most in 1usize..600) {
            let tail = Excerpt::tail(&text, most);
            let head = Excerpt::head(&text, most);
            for one in [&tail, &head] {
                prop_assert!(one.as_str().chars().count() <= most + 1);
                prop_assert!(!one.to_string().chars().any(char::is_control));
            }
        }

        /// An address anywhere in a failure is gone from its excerpt, however it is cut.
        #[test]
        fn no_address_survives(
            before in "[a-z ]{0,600}",
            user in "[a-z]{1,12}",
            after in "[a-z ]{0,600}",
            most in 1usize..600,
        ) {
            let text = format!("{before} {user}@mail.example.org {after}");
            prop_assert!(!Excerpt::tail(&text, most).as_str().contains('@'));
            prop_assert!(!Excerpt::head(&text, most).as_str().contains('@'));
        }
    }

    /// The recogniser's time over the excerpt of a long message: 2 MB of mixed-script prose with an
    /// address every 4 KB. Printed as a measurement; run with `--release --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, run by hand"]
    fn the_recogniser_over_a_long_message_measured() {
        let paragraph = "Ada wrote that the box was slow. Привет, мир. 你好，世界。 Done at 12:30; see https://x.example/a?b=c. ";
        let address = "ada@mail.example.test";
        let mut message = String::new();
        while message.len() < 2_000_000 {
            for _ in 0..40 {
                message.push_str(paragraph);
            }
            message.push_str(address);
            message.push(' ');
        }
        for (what, run) in [
            (
                "replace_addresses",
                &(|| drop(suzatary_address::replace_addresses(&message, ADDRESS))) as &dyn Fn(),
            ),
            ("Excerpt::of", &|| drop(Excerpt::of(&message))),
        ] {
            let started = std::time::Instant::now();
            for _ in 0..5 {
                run();
            }
            println!(
                "{what}: {:?} per pass over {} bytes",
                started.elapsed() / 5,
                message.len()
            );
        }
    }
}
