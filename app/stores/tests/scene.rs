//! The claims and cases of the digest's and the signatures' tests. A world is built where it
//! belongs, in a line, with a method for each variation (`Box` beside the digest's laws, `fresh`
//! and its steps beside the signatures'); what the two files share is the language of a check.
//!
//! - [`claim`] states one equality and names its step, so a miss reads `step `<name>`: want
//!   <value>, got <value>`.
//! - [`each`] runs one check over a table of cases or a script of steps and names the row that
//!   failed. A script is a table whose rows are steps, and the world is what the check closes over.
//!
//! Both answer a [`Verdict`], so a plain test and a property test use the same checks: the test
//! returns it, and proptest reads the same value.
//!
//! Laws: `claim(s, a, b)` is `Ok` exactly when `a == b`; `each(rows, check)` is `Ok` exactly when
//! `check` is `Ok` on every row, and an empty table passes; the first miss ends the run and the
//! rows after it do not run, so a later row never reads a world a wrong row left.

use std::fmt::Debug;

use proptest::test_runner::TestCaseError;

/// What a check answers.
pub type Verdict = Result<(), TestCaseError>;

pub fn claim<T: Debug + PartialEq + ?Sized>(step: &str, got: &T, want: &T) -> Verdict {
    if got == want {
        return Ok(());
    }
    Err(TestCaseError::fail(format!(
        "step `{step}`: want {want:?}, got {got:?}"
    )))
}

pub fn each<R: Debug>(rows: impl IntoIterator<Item = R>, check: impl Fn(&R) -> Verdict) -> Verdict {
    rows.into_iter().try_for_each(|row| {
        check(&row).map_err(|miss| TestCaseError::fail(format!("case {row:?}: {miss}")))
    })
}
