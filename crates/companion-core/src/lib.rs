//! Deterministic presentation state. Never grants authority to execute an action.
pub mod script;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Expression {
    #[default]
    Calm,
    Warm,
    Listening,
    Curious,
    Thinking,
    Unsure,
    Delighted,
    Startled,
    Angry,
    Deflated,
    Bored,
    Sleeping,
    Sad,
}

pub const EXPRESSIONS: [Expression; 13] = {
    use Expression::*;
    [
        Calm, Warm, Listening, Curious, Thinking, Unsure, Delighted, Startled, Angry, Deflated,
        Bored, Sleeping, Sad,
    ]
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Listening,
    Working,
    Waiting,
    Speaking,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Start,
    Listen,
    Work {
        app: String,
        project: String,
        summary: String,
    },
    Wait {
        prompt: String,
    },
    Resume,
    Speak,
    Complete,
    Fail,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct View {
    pub run: u64,
    pub sequence: u64,
    pub phase: Phase,
    pub app: String,
    pub project: String,
    pub summary: String,
}

impl View {
    pub fn expression(&self) -> Expression {
        match self.phase {
            Phase::Listening => Expression::Listening,
            Phase::Working => Expression::Thinking,
            Phase::Waiting => Expression::Curious,
            Phase::Speaking => Expression::Warm,
            Phase::Failed => Expression::Unsure,
            Phase::Completed => Expression::Delighted,
            _ => Expression::Calm,
        }
    }

    /// One foreground run. A newer Start supersedes display state only.
    pub fn apply(&mut self, run: u64, sequence: u64, event: Event) -> bool {
        use Phase::*;
        if event == Event::Start {
            if run <= self.run || sequence != 1 {
                return false;
            }
            *self = Self {
                run,
                sequence,
                phase: Working,
                ..Self::default()
            };
            return true;
        }
        if run != self.run
            || sequence <= self.sequence
            || matches!(self.phase, Idle | Completed | Failed | Cancelled)
        {
            return false;
        }
        let waiting = self.phase == Waiting;
        self.phase = match event {
            Event::Cancel => Cancelled,
            Event::Fail => Failed,
            Event::Resume if waiting => Working,
            _ if waiting => return false,
            Event::Listen => Listening,
            Event::Work {
                app,
                project,
                summary,
            } => {
                self.app = app;
                self.project = project;
                self.summary = summary;
                self.sequence = sequence;
                self.phase = Working;
                return true;
            }
            Event::Wait { prompt } => {
                self.summary = prompt;
                self.sequence = sequence;
                self.phase = Waiting;
                return true;
            }
            Event::Speak => Speaking,
            Event::Complete => Completed,
            _ => return false,
        };
        self.summary.clear();
        self.sequence = sequence;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_survives_late_packets() {
        let mut v = View::default();
        assert!(v.apply(1, 1, Event::Start));
        assert!(v.apply(1, 3, Event::Cancel));
        assert!(!v.apply(1, 4, Event::Speak));
        assert!(v.apply(2, 1, Event::Start));
        assert!(!v.apply(1, 5, Event::Complete));
        assert_eq!(v.phase, Phase::Working);
    }
    #[test]
    fn waiting_requires_explicit_resume() {
        let mut v = View::default();
        assert!(v.apply(1, 1, Event::Start));
        assert!(v.apply(
            1,
            2,
            Event::Wait {
                prompt: "Confirm?".into()
            }
        ));
        assert!(!v.apply(1, 3, Event::Complete));
        assert_eq!(v.summary, "Confirm?");
        assert!(v.apply(1, 4, Event::Resume));
        assert!(v.summary.is_empty());
        assert!(!v.apply(1, 4, Event::Listen));
        assert!(!v.apply(1, 2, Event::Fail));
    }
    #[test]
    fn activity_is_scoped_to_run() {
        let mut v = View::default();
        assert!(!v.apply(0, 1, Event::Speak));
        assert!(v.apply(4, 1, Event::Start));
        assert!(v.apply(
            4,
            2,
            Event::Work {
                app: "Editor".into(),
                project: "Studio".into(),
                summary: "Reading".into()
            }
        ));
        assert_eq!(v.expression(), Expression::Thinking);
        assert_eq!(v.project, "Studio");
        assert!(v.apply(5, 1, Event::Start));
        assert!(v.project.is_empty() && v.app.is_empty() && v.summary.is_empty());
    }
}
