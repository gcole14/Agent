#![windows_subsystem = "windows"]
mod credentials;
mod session;
use gpui::{prelude::*, *};
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{Input, InputState},
};
use session::{Action, Settings};
use std::{sync::Arc, time::Duration};
use voice_settings::{Binding, clean_name};

const NAMES: [&str; 3] = ["JARVIS", "Ultron", "Cowboy"];
const TINT: [u32; 3] = [0x88ddff, 0xff987d, 0xc4ec98];
const ROLES: [&str; 2] = ["Thinking model", "Decision model"];
const KEY_LABELS: [&str; 2] = ["Thinking API key", "Decision API key"];

const MUTED: u32 = 0x9da9bc;
struct Launcher {
    prefs: Settings,
    keys: [Entity<InputState>; 2],
    name: Entity<InputState>,
    provider_fields: [[Entity<InputState>; 2]; 2],
    shortcuts: [Entity<InputState>; 2],
    art: [Arc<Image>; 3],
    busy: bool,
    status: String,
}
fn field(label: &'static str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(label))
}
fn caption(text: &'static str) -> Div {
    div().text_size(px(12.)).text_color(rgb(MUTED)).child(text)
}
fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn column() -> Div {
    div().flex().flex_col().gap_2()
}

impl Launcher {
    fn new(prefs: Settings, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let bytes: [&[u8]; 3] = [
            include_bytes!("../assets/jarvis.png"),
            include_bytes!("../assets/ultron.png"),
            include_bytes!("../assets/cowboy.png"),
        ];
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Optional")
                .default_value(prefs.name.clone())
        });
        let shortcuts = [&prefs.primary_shortcut, &prefs.alternate_shortcut]
            .map(|binding| cx.new(|cx| InputState::new(window, cx).default_value(binding.clone())));
        let provider_fields = [&prefs.thinking, &prefs.decision].map(|provider| {
            [&provider.endpoint, &provider.model]
                .map(|value| cx.new(|cx| InputState::new(window, cx).default_value(value.clone())))
        });
        Self {
            prefs,
            provider_fields,
            name,
            shortcuts,
            keys: [
                field(KEY_LABELS[0], window, cx),
                field(KEY_LABELS[1], window, cx),
            ],
            art: bytes.map(|b| Arc::new(Image::from_bytes(ImageFormat::Png, b.to_vec()))),
            busy: false,
            status: "Ready".into(),
        }
    }
    fn run(&mut self, action: Action, smoke: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if matches!(action, Action::Save | Action::Assistant | Action::Studio) {
            let [primary, alternate] = self
                .shortcuts
                .each_ref()
                .map(|input| input.read(cx).value().parse::<Binding>());
            let bindings = match (primary, alternate) {
                (Ok(primary), Ok(alternate)) if primary != alternate => Ok([primary, alternate]),
                (Ok(_), Ok(_)) => Err("Choose two different recording shortcuts.".into()),
                (Err(err), _) => Err(format!("Primary shortcut. {err}")),
                (_, Err(err)) => Err(format!("Alternate shortcut. {err}")),
            };
            match bindings {
                Ok([primary, alternate]) => {
                    self.prefs.name = clean_name(&self.name.read(cx).value());
                    self.prefs.primary_shortcut = primary.to_string();
                    self.prefs.alternate_shortcut = alternate.to_string();
                }
                Err(err) => {
                    self.status = err;
                    cx.notify();
                    return;
                }
            }
        }
        if matches!(action, Action::Save | Action::Assistant | Action::Studio) {
            for (i, [endpoint, model]) in self.provider_fields.iter().enumerate() {
                let provider =
                    session::provider(&endpoint.read(cx).value(), &model.read(cx).value(), i == 1);
                match provider {
                    Ok(provider) if i == 0 => self.prefs.thinking = provider,
                    Ok(provider) => self.prefs.decision = provider,
                    Err(err) => {
                        self.status = format!("{}. {err}", ROLES[i]);
                        cx.notify();
                        return;
                    }
                }
            }
        }
        let mut keys = [String::new(), String::new()];
        if matches!(action, Action::Assistant | Action::Save) {
            for (i, key) in self.keys.iter_mut().enumerate() {
                keys[i] = key.read(cx).value().to_string();
                *key = field(KEY_LABELS[i], window, cx);
            }
        }
        self.busy = true;
        self.status = match action {
            Action::Save => "Saving settings...",
            Action::Studio => "Studio session active",
            Action::Assistant => "Assistant session active  /  Allow time for model startup",
            Action::Preview => "Opening sample...",
        }
        .into();
        cx.notify();
        let settings = self.prefs.clone();
        let work = cx
            .background_executor()
            .spawn(async move { session::execute(action, settings, keys, smoke) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let ok = result.is_ok();
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.status = match result {
                    Ok(Some(updated)) => {
                        view.prefs = updated;
                        "Session closed".into()
                    }
                    Ok(None) if action == Action::Preview => {
                        "Playing sample on Windows default output".into()
                    }
                    Ok(None) => "Settings saved".into(),
                    Err(err) => err.to_string(),
                };
                cx.notify();
            });
            if smoke {
                std::process::exit(if ok { 0 } else { 1 });
            }
        })
        .detach();
    }
    fn button(
        &self,
        label: &'static str,
        action: Action,
        primary: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let disabled = self.busy;
        let tint = TINT[self.prefs.profile];
        div()
            .id(label)
            .flex()
            .items_center()
            .justify_center()
            .h(px(39.))
            .px_4()
            .rounded_lg()
            .bg(rgb(if primary { tint } else { 0x212733 }))
            .text_color(rgb(if primary { 0x11151c } else { 0xf0f3fa }))
            .font_weight(FontWeight::SEMIBOLD)
            .child(label)
            .when(disabled, |b| b.opacity(0.45))
            .when(!disabled, |b| {
                b.cursor_pointer()
                    .hover(|h| h.bg(rgb(if primary { 0xffffff } else { 0x333c4b })))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.run(action, false, window, cx)),
                    )
            })
    }
    fn choices(
        &self,
        group: &'static str,
        labels: &[&'static str],
        selected: usize,
        change: fn(&mut Settings, usize),
        cx: &mut Context<Self>,
    ) -> Div {
        let tint = TINT[self.prefs.profile];
        row()
            .w_full()
            .gap_1()
            .p_1()
            .bg(rgb(0x080a0f))
            .rounded_lg()
            .children(labels.iter().enumerate().map(|(i, &label)| {
                let active = i == selected;
                row()
                    .id((group, i))
                    .flex_1()
                    .h(px(32.))
                    .justify_center()
                    .rounded_md()
                    .text_color(rgb(if active { tint } else { MUTED }))
                    .child(label)
                    .when(active, |b| {
                        b.bg(rgb(0x222a36)).font_weight(FontWeight::SEMIBOLD)
                    })
                    .when(!self.busy, |b| {
                        b.cursor_pointer()
                            .hover(|h| h.bg(rgb(0x252b35)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                change(&mut this.prefs, i);
                                this.status = "Ready".into();
                                cx.notify();
                            }))
                    })
            }))
    }
}
impl Render for Launcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let index = self.prefs.profile;
        let tint = TINT[index];
        let profile = column()
            .w(px(292.))
            .h_full()
            .bg(black())
            .items_center()
            .justify_center()
            .gap_3()
            .child(caption("VOICE PROFILE"))
            .child(img(self.art[index].clone()).w(px(208.)).h(px(260.)))
            .child(
                div()
                    .text_size(px(29.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(tint))
                    .child(NAMES[index]),
            )
            .child(caption(
                [
                    "Measured and concise",
                    "Deliberate and theatrical",
                    "Relaxed and plainspoken",
                ][index],
            ))
            .child(
                div()
                    .mt_3()
                    .child(self.button("Play sample", Action::Preview, false, cx)),
            );
        let controls = column()
            .id("controls")
            .overflow_y_scroll()
            .h_full()
            .flex_1()
            .p_6()
            .gap_3()
            .child(
                row()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(23.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Companion"),
                    )
                    .child(caption("SESSION SETUP")),
            )
            .child(column().child(caption("Personality")).child(self.choices(
                "profile",
                &NAMES,
                index,
                |p, i| p.profile = i,
                cx,
            )))
            .child(
                column()
                    .child(caption(
                        "Recording shortcuts work while the assistant is focused",
                    ))
                    .child(
                        row()
                            .child(
                                column()
                                    .flex_1()
                                    .child(caption("Primary shortcut"))
                                    .child(Input::new(&self.shortcuts[0]).disabled(self.busy)),
                            )
                            .child(
                                column()
                                    .flex_1()
                                    .child(caption("Alternate shortcut"))
                                    .child(Input::new(&self.shortcuts[1]).disabled(self.busy)),
                            ),
                    )
                    .child(caption(
                        "Enter a shortcut like Ctrl+Space, Ctrl+Shift+R or F8.",
                    ))
                    .child(self.choices(
                        "mode",
                        &["Hold to talk", "Tap to toggle"],
                        self.prefs.toggle as usize,
                        |p, i| p.toggle = i == 1,
                        cx,
                    )),
            )
            .child(
                column()
                    .child(caption("Your name"))
                    .child(Input::new(&self.name).disabled(self.busy))
                    .child(caption("API keys are saved in Windows Credential Manager.")),
            )
            .children(ROLES.into_iter().enumerate().map(|(i, role)| {
                let [endpoint, model] = &self.provider_fields[i];
                column()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0x171c24))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(role))
                    .child(caption(if i == 0 {
                        "Answers your questions"
                    } else {
                        "Chooses an expression when enabled in Studio"
                    }))
                    .child(caption("API endpoint"))
                    .child(Input::new(endpoint).disabled(self.busy))
                    .child(
                        row()
                            .child(
                                column()
                                    .flex_1()
                                    .child(caption("Model ID"))
                                    .child(Input::new(model).disabled(self.busy)),
                            )
                            .child(
                                column()
                                    .flex_1()
                                    .child(caption("API key"))
                                    .child(Input::new(&self.keys[i]).disabled(self.busy)),
                            ),
                    )
            }));
        let footer = column()
            .px_6()
            .py_3()
            .border_t_1()
            .border_color(rgb(0x222a36))
            .child(caption(
                "Leave API keys blank to keep saved keys for the current endpoint.",
            ))
            .child(
                row()
                    .gap_2()
                    .child(div().size(px(7.)).rounded_full().bg(rgb(tint)))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(MUTED))
                            .child(self.status.clone()),
                    ),
            )
            .child(
                row()
                    .justify_between()
                    .child(self.button("Save", Action::Save, false, cx))
                    .child(self.button("Studio", Action::Studio, false, cx))
                    .child(self.button("Launch assistant", Action::Assistant, true, cx)),
            );
        div()
            .size_full()
            .flex()
            .bg(rgb(0x101319))
            .font_family("Segoe UI")
            .text_size(px(14.))
            .text_color(rgb(0xeff3fa))
            .child(profile)
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(controls.h_full().min_h_0())
                    .child(footer),
            )
    }
}

fn main() {
    let prefs = session::load(&session::root());
    let check = std::env::args().any(|a| a == "--check");
    let session_check = std::env::args().any(|a| a == "--check-session");
    Application::new().run(move |cx| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        let bounds = Bounds::centered(None, size(px(800.), px(650.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(720.), px(460.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Companion".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| {
                let view = cx.new(|cx| Launcher::new(prefs, window, cx));
                if session_check {
                    view.update(cx, |v, cx| v.run(Action::Assistant, true, window, cx));
                }
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .expect("create Companion window");
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        if check {
            cx.spawn(async move |cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(1400))
                    .await;
                let _ = cx.update(|cx| cx.quit());
            })
            .detach();
        }
        cx.activate(true);
    });
}
