//! When the correction loop stops (§9.2). An attempt is one message to the
//! model and what it does until its next answer.

use std::collections::{BTreeMap, BTreeSet};

struct Sent {
    state: String,
    failures: BTreeSet<String>,
}

pub struct Attempts {
    max: u32,
    sent: Vec<Sent>,
    /// The attempt that first reported a failure, by fingerprint.
    reported: BTreeMap<String, u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// Send the failures: this is attempt `n`, from 1.
    Correct(u32),
    /// No more, with the reason.
    Stop(String),
}

impl Attempts {
    pub fn new(max: u32) -> Self {
        Self {
            max,
            sent: Vec::new(),
            reported: BTreeMap::new(),
        }
    }

    pub fn max(&self) -> u32 {
        self.max
    }

    pub fn made(&self) -> u32 {
        u32::try_from(self.sent.len()).unwrap_or(u32::MAX)
    }

    /// The attempts that already reported each failure (VER-46).
    pub fn reported(&self) -> &BTreeMap<String, u32> {
        &self.reported
    }

    /// What to do with `failures`, found on source state `state`.
    pub fn next(&mut self, state: &str, failures: &BTreeSet<String>) -> Next {
        if let Some((last, earlier)) = self.sent.split_last() {
            if last.state == state {
                return Next::Stop("the model changed nothing".to_string());
            }
            if earlier.iter().any(|s| s.state == state) {
                return Next::Stop("the model went back to an earlier version".to_string());
            }
            // Twice in a row, all that was reported is still there.
            let kept = |before: &Sent, after: &BTreeSet<String>| before.failures.is_subset(after);
            if let Some(before) = earlier.last() {
                if kept(before, &last.failures) && kept(last, failures) {
                    return Next::Stop("two corrections in a row fixed nothing".to_string());
                }
            }
        }
        if self.made() >= self.max {
            return Next::Stop(match self.max {
                1 => "still failing after 1 correction".to_string(),
                n => format!("still failing after {n} corrections"),
            });
        }
        self.sent.push(Sent {
            state: state.to_string(),
            failures: failures.clone(),
        });
        let attempt = self.made();
        for failure in failures {
            self.reported.entry(failure.clone()).or_insert(attempt);
        }
        Next::Correct(attempt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The answers to a sequence of (state, failures).
    fn run(steps: &[(&str, &[&str])]) -> Vec<Next> {
        let mut attempts = Attempts::new(3);
        let one = |(state, failures): &(&str, &[&str])| {
            let failures = failures.iter().map(|f| f.to_string()).collect();
            attempts.next(state, &failures)
        };
        steps.iter().map(one).collect()
    }

    fn stopped(next: Option<Next>) -> String {
        match next {
            Some(Next::Stop(why)) => why,
            other => panic!("{other:?}"),
        }
    }

    /// AT-29 to AT-32.
    #[test]
    fn the_loop_ends() {
        let mut all = run(&[("a", &["1"]), ("b", &["2"]), ("c", &["3"]), ("d", &["4"])]);
        assert!(stopped(all.pop()).contains("after 3 corrections"));
        assert_eq!(all, [1, 2, 3].map(Next::Correct));

        let mut all = run(&[("a", &["1"]), ("b", &["1"]), ("c", &["1"])]);
        assert!(stopped(all.pop()).contains("fixed nothing"));
        assert_eq!(all.len(), 2);

        assert!(stopped(run(&[("a", &["1"]), ("a", &["1"])]).pop()).contains("changed nothing"));
        let cycle = run(&[("a", &["1"]), ("b", &["2"]), ("a", &["1"])]).pop();
        assert!(stopped(cycle).contains("earlier version"));
    }

    #[test]
    fn a_failure_that_goes_is_progress_even_with_more_after_it() {
        let all = run(&[("a", &["1"]), ("b", &["1"]), ("c", &["2", "3"])]);
        assert_eq!(all.last(), Some(&Next::Correct(3)));
    }
}
