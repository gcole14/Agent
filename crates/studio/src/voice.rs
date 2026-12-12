//! Opt-in client for the local audio sidecar. No device handles on the UI thread.
use serde::Deserialize;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
};

#[derive(Deserialize)]
struct Reply {
    id: u64,
    kind: String,
    text: String,
    level: f32,
}
#[derive(Default, PartialEq, Debug)]
enum State {
    #[default]
    Ready,
    Opening,
    Listening,
    Working,
    Playing,
}
#[derive(Default)]
struct Session {
    id: u64,
    state: State,
    status: String,
    timing: String,
    level: f32,
    transcript: Option<String>,
}
impl Session {
    fn advance(&mut self, state: State, status: &str) {
        self.id += 1;
        self.state = state;
        self.level = 0.;
        self.status = status.into();
        self.transcript = None;
        self.timing.clear();
    }
    fn apply(&mut self, r: Reply) {
        if r.id != self.id || self.state == State::Ready {
            return;
        }
        match r.kind.as_str() {
            "input" if self.state == State::Listening => {
                self.level = self.level * 0.35 + r.level.clamp(0., 1.) * 0.65;
                return;
            }
            "level" => {
                self.state = State::Playing;
                self.level = self.level * 0.55 + r.level.clamp(0., 1.) * 0.45;
                return;
            }
            "timing" | "segment" => {
                self.timing = r.text;
                return;
            }
            "listening" if self.state == State::Opening => self.state = State::Listening,
            "working" => {
                self.level = 0.;
                self.state = State::Working;
            }
            "transcript" => {
                self.transcript = Some(r.text);
                self.state = State::Ready;
                self.status = "Transcript ready for review.".into();
                return;
            }
            "done" | "error" => {
                self.state = State::Ready;
                self.level = 0.;
            }
            _ => return,
        }
        self.status = r.text;
    }
}

pub struct Voice {
    session: Session,
    send: mpsc::Sender<String>,
    receive: mpsc::Receiver<Reply>,
    held: bool,
}
impl Voice {
    pub fn new() -> Self {
        let (send, commands) = mpsc::channel::<String>();
        let (replies, receive) = mpsc::channel();
        thread::spawn(move || {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let Ok(mut child) = Command::new(root.join("local/voice-env/Scripts/python.exe"))
                .arg("-B")
                .arg(root.join("voice/bridge.py"))
                .env("PYTHONUTF8", "1")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
            else {
                return;
            };
            let mut input = child.stdin.take().unwrap();
            let output = child.stdout.take().unwrap();
            let reader = thread::spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    if let Ok(r) = serde_json::from_str(&line)
                        && replies.send(r).is_err()
                    {
                        break;
                    }
                }
            });
            for command in commands {
                if writeln!(input, "{command}").is_err() {
                    break;
                }
            }
            drop(input);
            for _ in 0..20 {
                if child.try_wait().ok().flatten().is_some() {
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(25));
            }
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
        });
        let mut voice = Self {
            session: Session::default(),
            send,
            receive,
            held: false,
        };
        voice.check();
        voice
    }
    fn send(&self, op: &str, text: &str) {
        let _ = self
            .send
            .send(serde_json::json!({"id":self.session.id,"op":op,"text":text}).to_string());
    }
    fn check(&mut self) {
        self.session
            .advance(State::Working, "Checking local worker...");
        self.send("check", "");
    }
    pub fn stop(&mut self) {
        self.held = false;
        self.session.advance(State::Ready, "Stopped.");
        self.send("stop", "");
    }
    pub fn press(&mut self, down: bool) {
        if down == self.held {
            return;
        }
        self.held = down;
        if down {
            self.session
                .advance(State::Opening, "Opening microphone...");
            self.send("record", "");
        } else {
            self.session.state = State::Working;
            self.session.level = 0.;
            self.session.status = "Finishing recording...".into();
            self.send("release", "");
        }
    }
    pub fn update(&mut self) {
        loop {
            match self.receive.try_recv() {
                Ok(r) => self.session.apply(r),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.session.state = State::Ready;
                    self.session.level = 0.;
                    self.session.status = "Audio helper offline. Check setup and restart.".into();
                    break;
                }
            }
        }
        if !matches!(self.session.state, State::Opening | State::Listening) {
            self.held = false;
        }
    }
    pub fn pose(&self) -> Option<usize> {
        match self.session.state {
            State::Opening | State::Listening => Some(2),
            State::Working => Some(4),
            State::Playing => Some(1),
            State::Ready => None,
        }
    }
    pub fn level(&self) -> f32 {
        self.session.level
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, text: &mut String) {
        if let Some(t) = self.session.transcript.take() {
            *text = t;
        }
        ui.heading("Local voice");
        ui.label("Hold F8 while speaking, or click Record and then Finish. Up to 15 seconds.");
        let busy = self.session.state != State::Ready;
        if self.held {
            if ui.button("Finish and transcribe").clicked() {
                self.press(false);
            }
        } else if ui.button("Record").clicked() {
            self.press(true);
        }
        if self.session.state == State::Listening {
            ui.add(
                egui::ProgressBar::new(self.session.level)
                    .text("Mic input")
                    .fill(egui::Color32::from_rgb(40, 167, 113)),
            );
        }
        if self.session.state == State::Playing {
            ui.label("Playing locally");
        } else {
            ui.label(&self.session.status);
        }
        if !self.session.timing.is_empty() {
            ui.small(&self.session.timing);
        }
        if busy && ui.button("Stop").clicked() {
            self.stop();
        }
        ui.separator();
        ui.label("Transcript or text to read");
        ui.add_enabled(
            !busy,
            egui::TextEdit::multiline(text)
                .desired_width(f32::INFINITY)
                .desired_rows(4)
                .char_limit(1200),
        );
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !busy && !text.trim().is_empty() && text.chars().count() <= 1200,
                    egui::Button::new("Read aloud"),
                )
                .clicked()
            {
                self.session.advance(State::Working, "Generating speech...");
                self.send("speak", text);
            }
            if ui
                .add_enabled(!busy, egui::Button::new("Check worker"))
                .clicked()
            {
                self.check();
            }
        });
        ui.small(
            "Only the local speech worker receives audio or text. No assistant model is connected.",
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn reply(id: u64, kind: &str) -> Reply {
        Reply {
            id,
            kind: kind.into(),
            text: "sample".into(),
            level: 0.9,
        }
    }
    #[test]
    #[ignore = "requires the local voice sidecar and model worker"]
    fn local_voice_contract() {
        let mut voice = Voice::new();
        let reply = voice
            .receive
            .recv_timeout(std::time::Duration::from_secs(8))
            .unwrap();
        assert_eq!(reply.kind, "done", "{}", reply.text);
        assert!(reply.text.contains("Dictation: ready"));
        voice.session.apply(reply);
        assert_eq!(voice.session.state, State::Ready);
    }
    #[test]
    fn input_levels_never_trigger_playback() {
        let mut s = Session::default();
        s.advance(State::Opening, "");
        s.apply(reply(1, "listening"));
        s.apply(reply(1, "input"));
        assert_eq!(s.state, State::Listening);
        assert!(s.level > 0.);
        s.apply(reply(1, "working"));
        s.apply(reply(1, "input"));
        assert_eq!(s.state, State::Working);
        assert_eq!(s.level, 0.);
    }
    #[test]
    fn stale_playback_and_transcripts_are_ignored() {
        let mut s = Session::default();
        s.advance(State::Working, "");
        s.apply(reply(1, "level"));
        assert!(s.level > 0.);
        s.advance(State::Opening, "");
        for kind in ["level", "done", "transcript", "error"] {
            s.apply(reply(1, kind));
        }
        assert_eq!(s.state, State::Opening);
        assert!(s.transcript.is_none());
        assert_eq!(s.level, 0.);
        s.apply(reply(2, "transcript"));
        assert_eq!(s.transcript.as_deref(), Some("sample"));
        s.apply(reply(2, "level"));
        assert_eq!(s.state, State::Ready);
    }
}
