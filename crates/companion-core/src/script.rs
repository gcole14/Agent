//! Deterministic, nonblocking scripted coordinator for the milestone demo.
//! All effects are simulated; this module never writes a note or performs I/O.

use std::time::Duration;

use crate::{Event, Phase, View};

const WORK_DELAY: Duration = Duration::from_secs(15);
const RESUME_DELAY: Duration = Duration::from_secs(1);
const SPEECH_DELAY: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Preparing { due: Duration, fail: bool },
    Resuming { due: Duration },
    Speaking { due: Duration },
}

/// A deterministic demonstration of request, approval, and simulated speech.
#[derive(Debug, Default)]
pub struct Script {
    pub view: View,
    pub request: String,
    pub result: String,
    pub log: Vec<String>,
    step: Option<Step>,
}

impl Script {
    /// Starts a simulated note-preparation run. Invalid starts are ignored.
    pub fn start(&mut self, request: &str, fail: bool, now: Duration) {
        if self.busy() || request.trim().is_empty() {
            return;
        }

        self.request = request.trim().to_owned();
        self.result.clear();
        self.log.clear();
        let run = self.view.run.wrapping_add(1).max(1);
        self.view.apply(run, 1, Event::Start);
        self.view.apply(
            run,
            2,
            Event::Work {
                app: "Notes".into(),
                project: "Companion".into(),
                summary: "Drafting your note for review.".into(),
            },
        );
        self.log.push(format!("Requested: {}", self.request));
        self.step = Some(Step::Preparing {
            due: now.saturating_add(WORK_DELAY),
            fail,
        });
    }

    /// Advances due transitions without waiting or doing work on another thread.
    pub fn tick(&mut self, now: Duration) {
        loop {
            let Some(step) = self.step else { return };
            match step {
                Step::Preparing { due, fail } if now >= due => {
                    if fail {
                        self.view
                            .apply(self.view.run, self.view.sequence + 1, Event::Fail);
                        self.log
                            .push("Simulated preparation failed; no note was saved.".into());
                        self.step = None;
                    } else {
                        let prompt = format!(
                            "Simulate reading this note aloud?\n\n{}\n\nNo note will be saved.",
                            self.request
                        );
                        self.view.apply(
                            self.view.run,
                            self.view.sequence + 1,
                            Event::Wait { prompt },
                        );
                        self.log.push("Draft ready for review.".into());
                        self.step = None;
                    }
                    return;
                }
                Step::Resuming { due } if now >= due => {
                    self.view
                        .apply(self.view.run, self.view.sequence + 1, Event::Speak);
                    self.result = format!("{} (no note saved)", self.request);
                    self.log.push("Playing silent preview.".into());
                    self.step = Some(Step::Speaking {
                        due: now.saturating_add(SPEECH_DELAY),
                    });
                }
                Step::Speaking { due } if now >= due => {
                    self.view
                        .apply(self.view.run, self.view.sequence + 1, Event::Complete);
                    self.log.push("Preview finished.".into());
                    self.step = None;
                    return;
                }
                _ => return,
            }
        }
    }

    /// Applies an approval only to the current run while it is awaiting approval.
    pub fn decide(&mut self, run: u64, approve: bool, now: Duration) {
        if run != self.view.run || self.view.phase != Phase::Waiting {
            return;
        }
        if approve {
            if self.view.apply(run, self.view.sequence + 1, Event::Resume) {
                self.log.push("Approved. Preparing preview.".into());
                self.step = Some(Step::Resuming {
                    due: now.saturating_add(RESUME_DELAY),
                });
            }
        } else if self.view.apply(run, self.view.sequence + 1, Event::Cancel) {
            self.log
                .push("Declined; simulated run cancelled. No note was saved.".into());
        }
    }

    /// Cancels the current nonterminal run; late or stale cancellations do nothing.
    pub fn cancel(&mut self, run: u64) {
        if run != self.view.run
            || matches!(
                self.view.phase,
                Phase::Idle | Phase::Completed | Phase::Failed | Phase::Cancelled
            )
        {
            return;
        }
        if self.view.apply(run, self.view.sequence + 1, Event::Cancel) {
            self.step = None;
            self.result.clear();
            self.log
                .push("Cancelled simulated run. No note was saved.".into());
        }
    }

    pub fn busy(&self) -> bool {
        matches!(
            self.view.phase,
            Phase::Working | Phase::Waiting | Phase::Speaking
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn approval_runs_through_simulated_speech_to_completion() {
        let mut script = Script::default();
        script.start("Draft a welcome note", false, t(0));
        assert_eq!(script.view.phase, Phase::Working);
        assert_eq!(script.view.app, "Notes");
        assert_eq!(script.view.project, "Companion");
        script.tick(t(14));
        assert_eq!(script.view.phase, Phase::Working);
        script.tick(t(15));
        assert_eq!(script.view.phase, Phase::Waiting);
        assert!(script.view.summary.contains("Draft a welcome note"));
        assert!(script.busy());
        let run = script.view.run;
        script.decide(run, true, t(20));
        assert_eq!(script.view.phase, Phase::Working);
        script.tick(t(21));
        assert_eq!(script.view.phase, Phase::Speaking);
        assert!(script.result.contains("no note saved"));
        script.tick(t(23));
        assert_eq!(script.view.phase, Phase::Completed);
        assert!(!script.busy());
    }

    #[test]
    fn decline_and_cancel_are_terminal_and_distinct() {
        let mut declined = Script::default();
        declined.start("Note", false, t(0));
        declined.tick(t(15));
        declined.decide(declined.view.run, false, t(15));
        assert_eq!(declined.view.phase, Phase::Cancelled);
        assert!(declined.log.last().unwrap().starts_with("Declined"));

        let mut cancelled = Script::default();
        cancelled.start("Note", false, t(0));
        let run = cancelled.view.run;
        cancelled.cancel(run);
        assert_eq!(cancelled.view.phase, Phase::Cancelled);
        assert!(cancelled.log.last().unwrap().starts_with("Cancelled"));
        cancelled.tick(t(30));
        assert_eq!(cancelled.view.phase, Phase::Cancelled);
    }

    #[test]
    fn simulated_failure_occurs_after_work_delay() {
        let mut script = Script::default();
        script.start("Note", true, t(0));
        script.tick(t(15));
        assert_eq!(script.view.phase, Phase::Failed);
        assert!(script.log.last().unwrap().contains("failed"));
    }

    #[test]
    fn pending_review_is_exclusive_and_cancel_clears_speech() {
        let mut s = Script::default();
        s.start("First", false, t(0));
        s.tick(t(15));
        let run = s.view.run;
        s.tick(t(800));
        s.start("Other", true, t(801));
        s.decide(run + 1, true, t(802));
        assert_eq!(s.view.phase, Phase::Waiting);
        assert_eq!(s.request, "First");
        s.cancel(run);
        s.decide(run, true, t(803));
        assert_eq!(s.view.phase, Phase::Cancelled);
        s.start("Second", false, t(804));
        s.tick(t(819));
        s.decide(run, true, t(820));
        assert_eq!(s.view.phase, Phase::Waiting);
        assert!(!s.log.join(" ").contains("First"));
        s.decide(s.view.run, true, t(820));
        s.tick(t(821));
        s.cancel(s.view.run);
        s.tick(t(900));
        assert_eq!(s.view.phase, Phase::Cancelled);
        assert!(s.result.is_empty());
    }
    #[test]
    fn rejects_blank_concurrent_and_stale_inputs() {
        let mut script = Script::default();
        script.start("  ", false, t(0));
        assert_eq!(script.view.phase, Phase::Idle);
        script.start("First", false, t(0));
        let run = script.view.run;
        script.start("Second", false, t(1));
        assert_eq!(script.request, "First");
        script.decide(run + 1, true, t(1));
        script.tick(t(15));
        script.decide(run, true, t(15));
        assert_eq!(script.view.phase, Phase::Working);
        script.tick(t(16));
        assert_eq!(script.view.phase, Phase::Speaking);
    }
}
