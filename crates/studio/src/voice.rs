//! Opt-in client for the local audio sidecar. No device handles on the UI thread.
use serde::Deserialize;
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
};
use voice_settings::{Binding, Key as RecordingKey, Modifiers, Preferences};
use winit::{
    event::{ElementState, KeyEvent},
    keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey},
    platform::modifier_supplement::KeyEventExtModifierSupplement,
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

struct Shortcut {
    bindings: [Binding; 2],
    active: [Option<PhysicalKey>; 2],
    modifiers: ModifiersState,
    toggle: bool,
    last: String,
}
impl Default for Shortcut {
    fn default() -> Self {
        let mut preferences = Preferences::default();
        preferences.normalize();
        Self {
            bindings: [
                preferences
                    .primary_shortcut
                    .parse()
                    .expect("normalized binding"),
                preferences
                    .alternate_shortcut
                    .parse()
                    .expect("normalized binding"),
            ],
            active: [None; 2],
            modifiers: ModifiersState::empty(),
            toggle: false,
            last: String::new(),
        }
    }
}
impl Shortcut {
    fn pressed(&self) -> bool {
        self.active.iter().any(Option::is_some)
    }

    fn matches(&self, physical: PhysicalKey, logical: Key) -> Option<usize> {
        if self.modifiers.super_key() {
            return None;
        }
        let modifiers = Modifiers {
            ctrl: self.modifiers.control_key(),
            alt: self.modifiers.alt_key(),
            shift: self.modifiers.shift_key(),
        };
        [recording_key(logical), physical_recording_key(physical)]
            .into_iter()
            .flatten()
            .find_map(|key| {
                self.bindings
                    .iter()
                    .position(|binding| *binding == Binding { key, modifiers })
            })
    }

    fn edge(&mut self, slot: usize, key: PhysicalKey, down: bool, held: bool) -> Option<bool> {
        let was_pressed = self.pressed();
        self.active[slot] = down.then_some(key);
        self.last = format!(
            "{} {} received",
            self.bindings[slot],
            if down { "press" } else { "release" }
        );
        if was_pressed == self.pressed() {
            return None;
        }
        if self.toggle {
            down.then_some(!held)
        } else {
            Some(down)
        }
    }
}

fn recording_key(logical: Key) -> Option<RecordingKey> {
    match logical {
        Key::Named(NamedKey::Space) => Some(RecordingKey::Space),
        Key::Character(text) if text.len() == 1 && text.as_bytes()[0].is_ascii_alphanumeric() => {
            Some(RecordingKey::Character(char::from(
                text.as_bytes()[0].to_ascii_uppercase(),
            )))
        }
        _ => function_key(|_, named| logical == Key::Named(named)),
    }
}
fn physical_recording_key(physical: PhysicalKey) -> Option<RecordingKey> {
    if physical == PhysicalKey::Code(KeyCode::Space) {
        Some(RecordingKey::Space)
    } else {
        function_key(|code, _| physical == PhysicalKey::Code(code))
    }
}
fn function_key(matches: impl Fn(KeyCode, NamedKey) -> bool) -> Option<RecordingKey> {
    const FUNCTIONS: [(KeyCode, NamedKey); 24] = [
        (KeyCode::F1, NamedKey::F1),
        (KeyCode::F2, NamedKey::F2),
        (KeyCode::F3, NamedKey::F3),
        (KeyCode::F4, NamedKey::F4),
        (KeyCode::F5, NamedKey::F5),
        (KeyCode::F6, NamedKey::F6),
        (KeyCode::F7, NamedKey::F7),
        (KeyCode::F8, NamedKey::F8),
        (KeyCode::F9, NamedKey::F9),
        (KeyCode::F10, NamedKey::F10),
        (KeyCode::F11, NamedKey::F11),
        (KeyCode::F12, NamedKey::F12),
        (KeyCode::F13, NamedKey::F13),
        (KeyCode::F14, NamedKey::F14),
        (KeyCode::F15, NamedKey::F15),
        (KeyCode::F16, NamedKey::F16),
        (KeyCode::F17, NamedKey::F17),
        (KeyCode::F18, NamedKey::F18),
        (KeyCode::F19, NamedKey::F19),
        (KeyCode::F20, NamedKey::F20),
        (KeyCode::F21, NamedKey::F21),
        (KeyCode::F22, NamedKey::F22),
        (KeyCode::F23, NamedKey::F23),
        (KeyCode::F24, NamedKey::F24),
    ];
    FUNCTIONS
        .iter()
        .position(|&(code, named)| matches(code, named))
        .map(|index| RecordingKey::Function(index as u8 + 1))
}
#[derive(Default)]
struct Chat {
    history: Vec<(String, String)>,
    pending: Option<(u64, String)>,
    aloud: bool,
    web: bool,
    jev: bool,
}
const PROFILES: [&str; 3] = ["jarvis", "ultron", "cowboy"];
#[derive(Default)]
struct Profiles {
    selected: usize,
    status: std::collections::HashMap<String, String>,
    warning: String,
}
pub struct Voice {
    profiles: Profiles,
    chat: Chat,
    shortcut: Shortcut,
    preferences: Preferences,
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
            let root = crate::app_root();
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
            preferences: Preferences::default(),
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
        PROFILES[self.theme()]
    }
    fn prefs(&self) -> Preferences {
        let mut prefs = self.preferences.clone();
        prefs.profile = self.theme() + 1;
        prefs.toggle = self.shortcut.toggle;
        prefs.output = self
            .outputs
            .iter()
            .find(|(i, _)| Some(*i) == self.output)
            .map(|(_, n)| n.trim_end_matches(" (default)").to_string());
        prefs
    }
    fn restore(&mut self, mut p: Preferences) {
        p.normalize();
        self.profiles.selected = p.profile.min(PROFILES.len()).saturating_sub(1);
        self.shortcut.bindings = [
            p.primary_shortcut.parse().expect("normalized binding"),
            p.alternate_shortcut.parse().expect("normalized binding"),
        ];
        self.shortcut.toggle = p.toggle;
        self.preferences = p;
        if let Some(name) = &self.preferences.output {
            self.output = self
                .outputs
                .iter()
                .find(|(_, n)| n.trim_end_matches(" (default)") == name.as_str())
                .map(|(i, _)| *i);
            if self.output.is_none() {
                self.profiles.warning = "Saved output unavailable. Using Windows default.".into();
            }
        }
    }
    fn select_profile(&mut self, index: usize) {
        self.stop();
        self.chat.pending = None;
        self.profiles.selected = index;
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
            .advance(State::Working, "Waiting for Thinking model...");
        self.session.answer.clear();
        self.session.sources.clear();
        self.session.search_allowed = self.chat.web;
        self.chat.pending = Some((self.session.id, text.into()));
        let _=self.send.send(serde_json::json!({"id":self.session.id,"op":"ask","text":text,"profile":PROFILES[self.theme()],"voice":self.voice_name(),"output":self.output,
        "name":self.preferences.name,"history":self.chat.history,"aloud":self.chat.aloud,"web":self.chat.web,"jev":self.chat.jev}).to_string());
    }
    fn check(&mut self) {
        self.session
            .advance(State::Working, "Checking local worker...");
        self.send("check", "");
    }
    pub fn modifiers(&mut self, modifiers: ModifiersState) {
        self.shortcut.modifiers = modifiers;
    }
    pub fn blur(&mut self) {
        self.shortcut.modifiers = ModifiersState::empty();
        self.shortcut.active = [None; 2];
        if self.held || matches!(self.session.state, State::Opening | State::Listening) {
            self.stop();
        }
    }
    pub fn shortcut_key(&mut self, event: &KeyEvent, synthetic: bool) -> bool {
        let key = event.physical_key;
        let down = event.state == ElementState::Pressed;
        let active = self
            .shortcut
            .active
            .iter()
            .position(|&active| active == Some(key));
        let slot = if down {
            active.or_else(|| self.shortcut.matches(key, event.key_without_modifiers()))
        } else {
            active
        };
        let Some(slot) = slot else { return false };
        if !event.repeat
            && (!down || (!synthetic && self.shortcut.active[slot].is_none()))
            && let Some(record) = self.shortcut.edge(slot, key, down, self.held)
        {
            self.press(record);
        }
        true
    }
    pub fn stop(&mut self) {
        self.shortcut.active = [None; 2];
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
            for (i, label) in ["JARVIS", "Ultron", "Cowboy"].iter().enumerate() {
                ui.selectable_value(&mut selected, i, *label);
            }
        });
        if selected != self.theme() {
            self.select_profile(selected);
        }
        let available = self
            .profiles
            .status
            .get(self.voice_name())
            .is_some_and(|s| s == "Ready");
        if !available {
            ui.colored_label(
                egui::Color32::LIGHT_RED,
                "Add one 6-30 second clip for this voice, then check worker.",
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
                    "Your workspace is ready. Shall we begin?",
                    "What is this? What is this place?",
                    "Go Israel",
                ][selected],
            );
        }
        if !self.profiles.warning.is_empty() {
            ui.small(&self.profiles.warning);
        }
        ui.separator();
        let [primary, alternate] = self.shortcut.bindings;
        ui.small(format!("Primary: {primary}   Alternate: {alternate}"));
        ui.add_enabled_ui(!self.held && !self.shortcut.pressed(), |ui| {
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
            "Hold either recording shortcut while talking. 15 s limit."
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
        ui.heading("Ask Thinking model");
        ui.small(
            "Ask sends this text, your saved name and up to four previous turns to the Thinking model.",
        );
        ui.add_enabled_ui(!busy, |ui| {
            ui.checkbox(&mut self.chat.aloud, "Speak answer locally");
            ui.add_enabled(
                std::env::var("COMPANION_THINKING_ENDPOINT")
                    .map_or(true, |url| url == voice_settings::DEEPSEEK_ENDPOINT),
                egui::Checkbox::new(&mut self.chat.web, "Allow DeepSeek web search"),
            );
            ui.checkbox(&mut self.chat.jev, "Use Decision model for expression");
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !text.trim().is_empty() && (available || !self.chat.aloud),
                        egui::Button::new("Ask Thinking model"),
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
            preferences: Preferences::default(),
            session: Session::default(),
            chat: Chat::default(),
            profiles: Profiles::default(),
            outputs: vec![(6, "Speakers (default)".into())],
            output: Some(6),
        };
        v.chat.history.push(("a".into(), "b".into()));
        for i in [1, 2, 0, 1] {
            let old = v.session.id;
            v.select_profile(i);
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
            preferences: Preferences::default(),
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
        let mut shortcut = Shortcut::default();
        let space = PhysicalKey::Code(KeyCode::Space);
        let f8 = PhysicalKey::Code(KeyCode::F8);
        assert_eq!(shortcut.matches(space, Key::Named(NamedKey::Space)), None);
        shortcut.modifiers = ModifiersState::CONTROL;
        assert_eq!(
            shortcut.matches(space, Key::Named(NamedKey::Space)),
            Some(0)
        );
        assert_eq!(shortcut.edge(0, space, true, false), Some(true));
        shortcut.modifiers = ModifiersState::empty();
        assert_eq!(
            shortcut.matches(PhysicalKey::Code(KeyCode::F7), Key::Named(NamedKey::F8)),
            Some(1)
        );
        assert_eq!(shortcut.edge(1, f8, true, true), None);
        assert_eq!(shortcut.edge(0, space, false, true), None);
        assert_eq!(shortcut.edge(1, f8, false, true), Some(false));
        shortcut.toggle = true;
        assert_eq!(shortcut.edge(1, f8, true, false), Some(true));
        assert_eq!(shortcut.edge(1, f8, false, true), None);
        assert_eq!(shortcut.edge(0, space, true, true), Some(false));
        shortcut.bindings = ["Ctrl+Shift+R".parse().unwrap(), "F12".parse().unwrap()];
        shortcut.modifiers = ModifiersState::CONTROL | ModifiersState::SHIFT;
        let physical = PhysicalKey::Code(KeyCode::KeyR);
        assert_eq!(
            shortcut.matches(physical, Key::Character("r".into())),
            Some(0)
        );
        shortcut.modifiers = ModifiersState::CONTROL;
        assert_eq!(shortcut.matches(physical, Key::Character("r".into())), None);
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
