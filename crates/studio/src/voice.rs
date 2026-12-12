//! Opt-in client for the local audio sidecar. No device handles on the UI thread.
use serde::Deserialize;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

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
#[derive(Deserialize, PartialEq)]
struct Source {
    url: String,
    domain: String,
    title: String,
    quote: String,
}
#[derive(Default)]
struct Session {
    search_allowed: bool,
    answer: String,
    sources: Vec<Source>,
    notice: String,
    delighted: bool,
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
        self.delighted = false;
        self.notice.clear();
    }
    fn apply(&mut self, r: Reply) {
        if r.id != self.id || self.state == State::Ready {
            return;
        }
        match r.kind.as_str() {
            "answer" => {
                self.answer.push_str(&r.text);
                return;
            }
            "notice" => {
                self.notice = r.text;
                return;
            }
            "source" => {
                if let Ok(source) = serde_json::from_str::<Source>(&r.text)
                    && source.url.starts_with("https://")
                    && !self.sources.contains(&source)
                {
                    self.sources.push(source);
                }
                return;
            }
            "mood" => {
                self.delighted = r.text == "delighted";
                return;
            }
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

#[derive(Default)]
struct Shortcut {
    index: usize,
    toggle: bool,
    pressed: bool,
    last: String,
    ctrl: bool,
}
impl Shortcut {
    fn matches(&self, physical: &PhysicalKey, logical: &Key) -> bool {
        if self.index == 0 {
            return (self.ctrl || self.pressed)
                && (*physical == PhysicalKey::Code(KeyCode::Space)
                    || *logical == Key::Named(NamedKey::Space));
        }
        let (code, named) = [
            (KeyCode::F8, NamedKey::F8),
            (KeyCode::F9, NamedKey::F9),
            (KeyCode::F10, NamedKey::F10),
        ][self.index - 1];
        *physical == PhysicalKey::Code(code) || *logical == Key::Named(named)
    }
    fn edge(&mut self, down: bool, held: bool) -> Option<bool> {
        if self.pressed == down {
            return None;
        }
        self.pressed = down;
        self.last = format!(
            "{} {} received",
            ["Ctrl+Space", "F8", "F9", "F10"][self.index],
            if down { "press" } else { "release" }
        );
        if self.toggle {
            down.then_some(!held)
        } else {
            Some(down)
        }
    }
}
#[derive(Default)]
struct Chat {
    history: Vec<(String, String)>,
    pending: Option<(u64, String)>,
    aloud: bool,
    web: bool,
    jev: bool,
}
const PROFILES: [&str; 3] = ["builtin", "jarvis", "ultron"];
#[derive(Default, serde::Serialize, Deserialize, PartialEq)]
struct Preferences {
    profile: usize,
    clip: bool,
    shortcut: usize,
    toggle: bool,
    output: Option<String>,
}
#[derive(Default)]
struct Profiles {
    selected: usize,
    clip: bool,
    status: std::collections::HashMap<String, String>,
    warning: String,
}
pub struct Voice {
    profiles: Profiles,
    chat: Chat,
    shortcut: Shortcut,
    outputs: Vec<(i32, String)>,
    output: Option<i32>,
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
            chat: Chat {
                aloud: true,
                ..Default::default()
            },
            session: Session::default(),
            shortcut: Shortcut::default(),
            profiles: Profiles::default(),
            outputs: Vec::new(),
            output: None,
            send,
            receive,
            held: false,
        };
        voice.send("outputs", "");
        voice.send("preferences", "");
        voice.check();
        voice
    }
    pub fn theme(&self) -> usize {
        self.profiles.selected
    }
    fn voice_name(&self) -> &'static str {
        if self.profiles.clip {
            PROFILES[self.theme()]
        } else {
            "builtin"
        }
    }
    fn prefs(&self) -> Preferences {
        Preferences {
            profile: self.theme(),
            clip: self.profiles.clip,
            shortcut: self.shortcut.index,
            toggle: self.shortcut.toggle,
            output: self
                .outputs
                .iter()
                .find(|(i, _)| Some(*i) == self.output)
                .map(|(_, n)| n.trim_end_matches(" (default)").to_string()),
        }
    }
    fn restore(&mut self, p: Preferences) {
        if p.profile >= PROFILES.len() || p.shortcut > 3 {
            return;
        }
        self.profiles.selected = p.profile;
        self.profiles.clip = p.clip;
        self.shortcut.index = p.shortcut;
        self.shortcut.toggle = p.toggle;
        if let Some(name) = p.output {
            self.output = self
                .outputs
                .iter()
                .find(|(_, n)| n.trim_end_matches(" (default)") == name)
                .map(|(i, _)| *i);
            if self.output.is_none() {
                self.profiles.warning = "Saved output unavailable. Using Windows default.".into();
            }
        }
    }
    fn select_profile(&mut self, index: usize, clip: bool) {
        self.stop();
        self.chat.pending = None;
        self.profiles.selected = index;
        self.profiles.clip = clip;
        self.session.status = "Profile switched.".into();
    }
    fn send(&self, op: &str, text: &str) {
        let _ = self.send.send(
            serde_json::json!({"id":self.session.id,"op":op,"text":text,"output":self.output,"voice":self.voice_name()})
                .to_string(),
        );
    }
    fn ask(&mut self, text: &str) {
        self.session
            .advance(State::Working, "Waiting for DeepSeek...");
        self.session.answer.clear();
        self.session.sources.clear();
        self.session.search_allowed = self.chat.web;
        self.chat.pending = Some((self.session.id, text.into()));
        let _=self.send.send(serde_json::json!({"id":self.session.id,"op":"ask","text":text,"profile":PROFILES[self.theme()],"voice":self.voice_name(),"output":self.output,
        "history":self.chat.history,"aloud":self.chat.aloud,"web":self.chat.web,"jev":self.chat.jev}).to_string());
    }
    fn check(&mut self) {
        self.session
            .advance(State::Working, "Checking local worker...");
        self.send("check", "");
    }
    pub fn modifiers(&mut self, ctrl: bool) {
        self.shortcut.ctrl = ctrl;
    }
    pub fn blur(&mut self) {
        self.shortcut.ctrl = false;
        self.shortcut.pressed = false;
        if self.held || matches!(self.session.state, State::Opening | State::Listening) {
            self.stop();
        }
    }
    pub fn matches_key(&self, physical: &PhysicalKey, logical: &Key) -> bool {
        self.shortcut.matches(physical, logical)
    }
    pub fn shortcut(&mut self, down: bool) {
        if let Some(record) = self.shortcut.edge(down, self.held) {
            self.press(record);
        }
    }
    pub fn stop(&mut self) {
        self.shortcut.pressed = false;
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
                Ok(r) if r.kind == "profiles" => {
                    if let Ok(map) = serde_json::from_str(&r.text) {
                        self.profiles.status = map;
                    }
                }
                Ok(r) if r.kind == "preferences" => {
                    if let Ok(p) = serde_json::from_str(&r.text) {
                        self.restore(p);
                    } else {
                        self.profiles.warning = "Voice settings unavailable.".into();
                    }
                }
                Ok(r) if r.kind == "outputs" => {
                    if let Ok(list) = serde_json::from_str(&r.text) {
                        self.outputs = list;
                    }
                }
                Ok(r) => {
                    if r.id == self.session.id
                        && r.kind == "done"
                        && let Some((id, q)) = self.chat.pending.take()
                        && id == r.id
                    {
                        self.chat.history.push((q, self.session.answer.clone()));
                        if self.chat.history.len() > 4 {
                            self.chat.history.remove(0);
                        }
                    }
                    self.session.apply(r)
                }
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
            State::Playing if self.session.delighted => Some(6),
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
        let before = self.prefs();
        ui.heading("Local voice");
        let mut selected = self.theme();
        ui.horizontal(|ui| {
            for (i, label) in ["Original", "JARVIS", "Ultron"].iter().enumerate() {
                ui.selectable_value(&mut selected, i, *label);
            }
        });
        let mut clip = self.profiles.clip;
        if selected != 0 {
            let status = self
                .profiles
                .status
                .get(PROFILES[selected])
                .map(String::as_str)
                .unwrap_or("Check managed worker");
            ui.checkbox(&mut clip, "Use local reference clip");
            ui.small(format!("{}.wav  /  {status}", PROFILES[selected]));
        }
        if selected != self.theme() || clip != self.profiles.clip {
            self.select_profile(selected, clip);
        }
        let available = self.voice_name() == "builtin"
            || self
                .profiles
                .status
                .get(self.voice_name())
                .is_some_and(|s| s == "Ready");
        if !available {
            ui.colored_label(
                egui::Color32::DARK_RED,
                "Clip unavailable. Uncheck to use built-in speech.",
            );
        }
        if ui
            .add_enabled(
                available && self.session.state == State::Ready,
                egui::Button::new("Preview voice"),
            )
            .clicked()
        {
            self.session.advance(State::Working, "Preparing preview...");
            self.send(
                "speak",
                [
                    "Ready when you are.",
                    "Your workspace is ready. Shall we begin?",
                    "Another perfectly ordinary day. How ambitious.",
                ][selected],
            );
        }
        if !self.profiles.warning.is_empty() {
            ui.small(&self.profiles.warning);
        }
        ui.separator();
        ui.add_enabled_ui(!self.held && !self.shortcut.pressed, |ui| {
            ui.horizontal(|ui| {
                for (i, label) in ["Ctrl+Space", "F8", "F9", "F10"].iter().enumerate() {
                    if ui
                        .selectable_value(&mut self.shortcut.index, i, *label)
                        .clicked()
                    {
                        self.shortcut.last.clear();
                    }
                }
            });
            ui.checkbox(&mut self.shortcut.toggle, "Tap to toggle");
        });
        ui.small(if !ui.input(|i| i.focused) {
            "Click this window to enable the shortcut."
        } else if self.shortcut.last.is_empty() {
            "Shortcut ready in this window."
        } else {
            &self.shortcut.last
        });
        ui.label(if self.shortcut.toggle {
            "Tap once to record, again to finish. 15 s limit."
        } else {
            "Hold the selected key while talking. 15 s limit."
        });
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
            ui.add(egui::ProgressBar::new(self.session.level).text("Speech output"));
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
        ui.add_enabled_ui(!busy, |ui| {
            ui.label("Audio output");
            let selected = self
                .outputs
                .iter()
                .find(|(i, _)| Some(*i) == self.output)
                .map(|(_, n)| n.as_str())
                .unwrap_or("Windows default");
            egui::ComboBox::from_id_salt("output")
                .width(ui.available_width())
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.output, None, "Windows default");
                    for (i, name) in &self.outputs {
                        ui.selectable_value(&mut self.output, Some(*i), name);
                    }
                });
            if ui.button("Test sound").clicked() {
                self.session.advance(State::Working, "Testing output...");
                self.send("tone", "");
            }
        });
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
                    available && !busy && !text.trim().is_empty() && text.chars().count() <= 1200,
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
        ui.separator();
        ui.heading("Ask DeepSeek");
        ui.small(
            "Ask sends this text and up to four previous turns to DeepSeek. Audio stays local.",
        );
        ui.add_enabled_ui(!busy, |ui| {
            ui.checkbox(&mut self.chat.aloud, "Speak answer locally");
            ui.checkbox(&mut self.chat.web, "Allow web search");
            ui.checkbox(&mut self.chat.jev, "Send this prompt to Jev for expression");
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !text.trim().is_empty() && (available || !self.chat.aloud),
                        egui::Button::new("Ask DeepSeek"),
                    )
                    .clicked()
                {
                    self.ask(text);
                }
                if ui.button("Clear chat").clicked() {
                    self.chat.history.clear();
                    self.chat.pending = None;
                    self.session.answer.clear();
                    self.session.sources.clear();
                    self.session.notice.clear();
                    text.clear();
                }
            });
        });
        let after = self.prefs();
        if before != after {
            let _ = self.send.send(
                serde_json::json!({"op":"preferences","id":self.session.id,"save":after})
                    .to_string(),
            );
        }
        if !self.session.notice.is_empty() {
            ui.small(&self.session.notice);
        }
        if !self.session.answer.is_empty() {
            ui.separator();
            ui.label(&self.session.answer);
        }
        if !self.session.answer.is_empty() && self.session.sources.is_empty() {
            ui.small(if !self.session.search_allowed {
                "Web search was off for this answer."
            } else if self
                .chat
                .pending
                .as_ref()
                .is_some_and(|(id, _)| *id == self.session.id)
                && busy
            {
                "Waiting for citations..."
            } else {
                "Search was allowed. No citations returned."
            });
        }
        if !self.session.sources.is_empty() {
            ui.separator();
            ui.strong("Sources");
            for source in &self.session.sources {
                let title = if source.title.is_empty() {
                    &source.domain
                } else {
                    &source.title
                };
                ui.hyperlink_to(title, &source.url);
                if !source.title.is_empty() {
                    ui.small(&source.domain);
                }
                if !source.quote.is_empty() {
                    ui.small(format!("Cited answer text: {}", source.quote));
                }
            }
        }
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
        let reply = loop {
            let r = voice
                .receive
                .recv_timeout(std::time::Duration::from_secs(8))
                .unwrap();
            if !matches!(r.kind.as_str(), "outputs" | "profiles" | "preferences") {
                break r;
            }
        };
        assert_eq!(reply.kind, "done", "{}", reply.text);
        assert!(reply.text.contains("Dictation: ready"));
        voice.session.apply(reply);
        assert_eq!(voice.session.state, State::Ready);
    }
    #[test]
    fn profile_switch_keeps_context_and_invalidates_audio() {
        let (send, commands) = mpsc::channel();
        let (_, receive) = mpsc::channel();
        let mut v = Voice {
            send,
            receive,
            held: false,
            shortcut: Shortcut::default(),
            session: Session::default(),
            chat: Chat::default(),
            profiles: Profiles::default(),
            outputs: vec![(6, "Speakers (default)".into())],
            output: Some(6),
        };
        v.chat.history.push(("a".into(), "b".into()));
        for i in [1, 2, 0, 1] {
            let old = v.session.id;
            v.select_profile(i, true);
            assert!(commands.recv().unwrap().contains("stop"));
            v.session.apply(reply(old, "level"));
            assert_eq!(v.level(), 0.);
            assert_eq!(v.voice_name(), PROFILES[i]);
            assert_eq!(v.chat.history.len(), 1);
        }
        let saved = v.prefs();
        v.outputs = vec![(8, "Speakers".into())];
        v.restore(saved);
        assert_eq!(v.output, Some(8));
    }
    #[test]
    fn focus_loss_only_cancels_capture() {
        let (send, commands) = mpsc::channel();
        let (_, receive) = mpsc::channel();
        let mut voice = Voice {
            send,
            receive,
            held: false,
            shortcut: Shortcut::default(),
            session: Session::default(),
            chat: Chat::default(),
            profiles: Profiles::default(),
            outputs: vec![],
            output: None,
        };
        voice.session.advance(State::Playing, "");
        voice.blur();
        assert_eq!(voice.session.state, State::Playing);
        assert!(commands.try_recv().is_err());
        voice.press(true);
        voice.blur();
        assert_eq!(voice.session.state, State::Ready);
        assert!(commands.try_recv().unwrap().contains("record"));
        assert!(commands.try_recv().unwrap().contains("stop"));
    }
    #[test]
    fn shortcut_edges_and_key_fallback() {
        let mut k = Shortcut::default();
        let space = PhysicalKey::Code(KeyCode::Space);
        assert!(!k.matches(&space, &Key::Named(NamedKey::Space)));
        k.ctrl = true;
        assert!(k.matches(&space, &Key::Named(NamedKey::Space)));
        assert_eq!(k.edge(true, false), Some(true));
        k.ctrl = false;
        assert!(k.matches(&space, &Key::Named(NamedKey::Space)));
        assert_eq!(k.edge(false, true), Some(false));
        k.index = 1;
        assert!(k.matches(&PhysicalKey::Code(KeyCode::F8), &Key::Named(NamedKey::F8)));
        assert!(k.matches(&PhysicalKey::Code(KeyCode::F7), &Key::Named(NamedKey::F8)));
        assert_eq!(k.edge(true, false), Some(true));
        assert_eq!(k.edge(true, true), None);
        assert_eq!(k.edge(false, true), Some(false));
        k.toggle = true;
        assert_eq!(k.edge(true, false), Some(true));
        assert_eq!(k.edge(false, true), None);
        assert_eq!(k.edge(true, true), Some(false));
    }
    #[test]
    fn sources_require_current_session_and_safe_link() {
        let mut s = Session::default();
        s.advance(State::Working, "");
        for (id, url) in [
            (0, "https://old.example"),
            (1, "file:///ignored"),
            (1, "https://example.org"),
            (1, "https://example.org"),
        ] {
            let mut r = reply(id, "source");
            r.text=serde_json::json!({"url":url,"domain":"example.org","title":"Evidence","quote":"Blue"}).to_string();
            s.apply(r);
        }
        assert_eq!(s.sources.len(), 1);
        assert_eq!(s.sources[0].quote, "Blue");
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
