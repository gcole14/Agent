#![windows_subsystem = "windows"]
mod credentials;
mod session;
mod ui;
mod update;
use gpui::{prelude::*, *};
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{Input, InputState},
};
use session::{Action, Settings};
use std::{sync::Arc, time::Duration};
use ui::{
    ACCENT, ACCENT_BORDER, ACCENT_SOFT, ACCENT_TEXT, BG_INPUT, BG_SIDEBAR, BG_WINDOW,
    BORDER_SUBTLE, Icon, SUCCESS, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, WARN, badge, card,
    column, divider, field_label, icon, muted, page_title, primary_button, row, secondary_button,
    section_heading, semibold,
};
use voice_settings::{Binding, clean_name};

const NAMES: [&str; 3] = ["JARVIS", "Ultron", "Cowboy"];
const TAGLINES: [&str; 3] = [
    "Measured and concise",
    "Deliberate and theatrical",
    "Relaxed and plainspoken",
];
const TINT: [u32; 3] = [0x88ddff, 0xff987d, 0xc4ec98];
const ROLES: [&str; 2] = ["Thinking model", "Decision model"];
const KEY_LABELS: [&str; 2] = ["Thinking API key", "Decision API key"];

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Assistant,
    Voice,
    Models,
    Updates,
}
const PAGES: [(Page, Icon, &str); 4] = [
    (Page::Assistant, Icon::Assistant, "Assistant"),
    (Page::Voice, Icon::Mic, "Voice"),
    (Page::Models, Icon::Models, "Models"),
    (Page::Updates, Icon::Download, "Updates"),
];

struct Launcher {
    prefs: Settings,
    keys: [Entity<InputState>; 2],
    name: Entity<InputState>,
    provider_fields: [[Entity<InputState>; 2]; 2],
    shortcuts: [Entity<InputState>; 2],
    art: [Arc<Image>; 3],
    logo: Arc<Image>,
    page: Page,
    /// A newer release found by the background check.
    update: Option<update::Release>,
    busy: bool,
    status: String,
}
fn field(label: &'static str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(label))
}

impl Launcher {
    fn new(prefs: Settings, updated: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            logo: Arc::new(Image::from_bytes(
                ImageFormat::Png,
                include_bytes!("../assets/agent.png").to_vec(),
            )),
            page: Page::Assistant,
            update: None,
            busy: false,
            status: if updated {
                format!("Updated to Agent {}", update::CURRENT)
            } else {
                "Ready".into()
            },
        }
    }
    /// Cleans up after a previous update, then checks the release feed now and every six hours.
    fn watch_updates(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let root = session::root();
            let cleanup = root.clone();
            cx.background_executor()
                .spawn(async move { update::cleanup(&cleanup) })
                .await;
            loop {
                let root = root.clone();
                let found = cx
                    .background_executor()
                    .spawn(async move { update::check(&root) })
                    .await;
                let alive = this.update(cx, |view, cx| {
                    if let Ok(Some(release)) = found
                        && release.is_newer()
                    {
                        view.update = Some(release);
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_secs(6 * 60 * 60))
                    .await;
            }
        })
        .detach();
    }
    fn check_updates(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if update::feed().is_none() {
            self.status = "Updates are not configured for this build.".into();
            cx.notify();
            return;
        }
        self.busy = true;
        self.status = "Checking for updates...".into();
        cx.notify();
        let root = session::root();
        let work = cx
            .background_executor()
            .spawn(async move { update::check(&root) });
        cx.spawn(async move |this, cx| {
            let found = work.await;
            let _ = this.update(cx, |view, cx| {
                view.busy = false;
                view.status = match found {
                    Ok(Some(release)) if release.is_newer() => {
                        let status = format!("Agent {} is available", release.version);
                        view.update = Some(release);
                        status
                    }
                    Ok(_) => format!("Agent {} is up to date", update::CURRENT),
                    Err(err) => err.to_string(),
                };
                cx.notify();
            });
        })
        .detach();
    }
    fn install_update(&mut self, cx: &mut Context<Self>) {
        let Some(release) = self.update.clone() else {
            return;
        };
        if self.busy {
            return;
        }
        self.busy = true;
        self.status = format!("Downloading Agent {}...", release.version);
        cx.notify();
        let root = session::root();
        let work = cx.background_executor().spawn(async move {
            let dependencies = update::install(&root, &release)?;
            update::restart(&root, dependencies)
        });
        cx.spawn(async move |this, cx| match work.await {
            Ok(()) => {
                let _ = cx.update(|cx| cx.quit());
            }
            Err(err) => {
                let _ = this.update(cx, |view, cx| {
                    view.busy = false;
                    view.status = err.to_string();
                    cx.notify();
                });
            }
        })
        .detach();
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
    fn action_button(
        &self,
        id: &'static str,
        glyph: Icon,
        label: &'static str,
        action: Action,
        primary: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let button = if primary {
            primary_button(id, Some(glyph), label, self.busy)
        } else {
            secondary_button(id, Some(glyph), label, self.busy)
        };
        button.when(!self.busy, |b| {
            b.on_click(cx.listener(move |this, _, window, cx| this.run(action, false, window, cx)))
        })
    }
    fn header(&self, title: &'static str, actions: impl IntoIterator<Item = Stateful<Div>>) -> Div {
        row()
            .justify_between()
            .h(px(64.))
            .mb_4()
            .child(page_title(title))
            .child(row().gap_3().children(actions))
    }
    fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let dot = if self.busy { WARN } else { SUCCESS };
        column()
            .w(px(236.))
            .h_full()
            .flex_none()
            .gap_0()
            .bg(rgb(BG_SIDEBAR))
            .border_r_1()
            .border_color(rgb(BORDER_SUBTLE))
            .px_4()
            .pt(px(18.))
            .pb_4()
            .child(
                row()
                    .h(px(56.))
                    .px(px(6.))
                    .gap_3()
                    .window_control_area(WindowControlArea::Drag)
                    .child(img(self.logo.clone()).size(px(34.)).rounded(px(8.)))
                    .child(semibold("Agent", 21.)),
            )
            .child(
                column()
                    .mt(px(22.))
                    .gap(px(6.))
                    .children(PAGES.map(|(page, glyph, label)| {
                        ui::nav_item(label, glyph, label, self.page == page)
                            .when(page == Page::Updates && self.update.is_some(), |b| {
                                b.child(div().ml_auto().size(px(8.)).rounded_full().bg(rgb(ACCENT)))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.page = page;
                                cx.notify();
                            }))
                    })),
            )
            .child(div().flex_1())
            .child(
                column()
                    .gap_1()
                    .px(px(6.))
                    .child(
                        row()
                            .items_start()
                            .child(
                                div()
                                    .mt(px(5.))
                                    .size(px(8.))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(rgb(dot)),
                            )
                            .child(muted(self.status.clone(), 12.5)),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("Agent v{}", update::CURRENT)),
                    ),
            )
    }
    fn update_banner(&self, cx: &mut Context<Self>) -> Option<Div> {
        let release = self.update.as_ref()?;
        Some(
            row()
                .justify_between()
                .mx(px(40.))
                .mb_2()
                .pl_4()
                .pr_1p5()
                .py_1p5()
                .rounded(px(10.))
                .bg(rgb(ACCENT_SOFT))
                .border_1()
                .border_color(rgb(ACCENT_BORDER))
                .child(row().child(icon(Icon::Download, 16., ACCENT_TEXT)).child(
                    div().text_size(px(13.)).text_color(rgb(ACCENT_TEXT)).child(
                        match release.summary() {
                            "" => format!(
                                "Agent v{} is available (current v{})",
                                release.version,
                                update::CURRENT
                            ),
                            notes => format!("Agent v{} is available  ·  {notes}", release.version),
                        },
                    ),
                ))
                .child(self.install_button("banner-install", cx).h(px(32.))),
        )
    }
    fn install_button(&self, id: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        primary_button(id, Some(Icon::Download), "Update and restart", self.busy)
            .when(!self.busy, |b| {
                b.on_click(cx.listener(|this, _, _, cx| this.install_update(cx)))
            })
    }

    fn assistant_page(&self, cx: &mut Context<Self>) -> Div {
        let index = self.prefs.profile;
        let art = card()
            .w(px(300.))
            .flex_none()
            .items_center()
            .p_5()
            .gap_3()
            .child(
                div()
                    .w_full()
                    .h(px(292.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.))
                    .bg(black())
                    .child(img(self.art[index].clone()).w(px(208.)).h(px(260.))),
            )
            .child(
                semibold(NAMES[index], 26.)
                    .mt_1()
                    .text_color(rgb(TINT[index])),
            )
            .child(muted(TAGLINES[index], 13.5))
            .child(
                self.action_button(
                    "sample",
                    Icon::Speaker,
                    "Play sample",
                    Action::Preview,
                    false,
                    cx,
                )
                .mt_1(),
            );
        let profiles = card()
            .child(section_heading("Personality"))
            .child(muted(
                "Sets the voice and conversational style. Chat history is kept.",
                13.,
            ))
            .children((0..3).map(|i| {
                let active = i == index;
                row()
                    .id(("profile", i))
                    .h(px(64.))
                    .px_3()
                    .gap_3()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(rgb(if active { ACCENT_BORDER } else { BORDER_SUBTLE }))
                    .bg(rgb(if active { ACCENT_SOFT } else { BG_INPUT }))
                    .child(
                        div()
                            .size(px(44.))
                            .flex_none()
                            .flex()
                            .justify_center()
                            .rounded(px(8.))
                            .bg(black())
                            .overflow_hidden()
                            .child(img(self.art[i].clone()).w(px(36.)).h(px(45.))),
                    )
                    .child(
                        column()
                            .gap_0p5()
                            .child(semibold(NAMES[i], 15.))
                            .child(muted(TAGLINES[i], 12.5)),
                    )
                    .child(div().flex_1())
                    .when(active, |b| b.child(badge("Selected")))
                    .when(!self.busy && !active, |b| {
                        b.cursor_pointer()
                            .hover(|h| h.border_color(rgb(ui::BORDER_HOVER)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.prefs.profile = i;
                                this.status = "Ready".into();
                                cx.notify();
                            }))
                    })
            }));
        let prefs = &self.prefs;
        let summary = |glyph, title: &'static str, value: String| {
            row()
                .h(px(52.))
                .gap_3()
                .child(icon(glyph, 20., TEXT_SECONDARY))
                .child(field_label(title).w(px(150.)))
                .child(muted(value, 13.5).truncate())
        };
        let session = card()
            .gap_0()
            .child(section_heading("Session").mb_1())
            .child(summary(
                Icon::Keyboard,
                "Recording",
                format!(
                    "{} or {}  ·  {}",
                    prefs.primary_shortcut,
                    prefs.alternate_shortcut,
                    if prefs.toggle {
                        "Tap to toggle"
                    } else {
                        "Hold to talk"
                    }
                ),
            ))
            .child(divider())
            .child(summary(
                Icon::Models,
                "Thinking model",
                prefs.thinking.model.clone(),
            ))
            .child(divider())
            .child(summary(
                Icon::User,
                "Your name",
                if prefs.name.is_empty() {
                    "Not set".into()
                } else {
                    prefs.name.clone()
                },
            ));
        column()
            .child(self.header(
                "Assistant",
                [
                    self.action_button(
                        "studio",
                        Icon::Studio,
                        "Studio",
                        Action::Studio,
                        false,
                        cx,
                    ),
                    self.action_button(
                        "launch",
                        Icon::Play,
                        "Launch assistant",
                        Action::Assistant,
                        true,
                        cx,
                    ),
                ],
            ))
            .child(
                row()
                    .items_start()
                    .gap_5()
                    .child(art)
                    .child(
                        column()
                            .flex_1()
                            .min_w_0()
                            .gap_5()
                            .child(profiles)
                            .child(session),
                    ),
            )
            .child(
                div()
                    .mt_4()
                    .text_size(px(12.5))
                    .text_color(rgb(TEXT_MUTED))
                    .child(
                        "Launch starts both local models and the voice window. Allow time for model startup. Close the voice window to release the models.",
                    ),
            )
    }

    fn voice_page(&self, cx: &mut Context<Self>) -> Div {
        let shortcut = |label: &'static str, input: &Entity<InputState>| {
            column()
                .flex_1()
                .child(field_label(label))
                .child(Input::new(input).disabled(self.busy))
        };
        let mode = row()
            .gap_1()
            .p_1()
            .rounded(px(11.))
            .bg(rgb(BG_INPUT))
            .border_1()
            .border_color(rgb(BORDER_SUBTLE))
            .children(
                ["Hold to talk", "Tap to toggle"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, label)| {
                        let active = (i == 1) == self.prefs.toggle;
                        ui::segment(("mode", i), label, active, self.busy).when(
                            !self.busy && !active,
                            |b| {
                                b.on_click(cx.listener(move |this, _, _, cx| {
                                    this.prefs.toggle = i == 1;
                                    cx.notify();
                                }))
                            },
                        )
                    }),
            );
        column()
            .gap_5()
            .child(self.header(
                "Voice",
                [self.action_button("save", Icon::Check, "Save", Action::Save, true, cx)],
            ))
            .child(
                card()
                    .child(section_heading("Recording shortcuts"))
                    .child(muted(
                        "Shortcuts work while the assistant window is focused.",
                        13.,
                    ))
                    .child(
                        row()
                            .gap_4()
                            .child(shortcut("Primary shortcut", &self.shortcuts[0]))
                            .child(shortcut("Alternate shortcut", &self.shortcuts[1])),
                    )
                    .child(muted(
                        "Type a binding like Ctrl+Space, Ctrl+Shift+R or F8. Letters, digits and Space need Ctrl or Alt.",
                        12.5,
                    ))
                    .child(divider().my_1())
                    .child(field_label("Recording mode"))
                    .child(mode),
            )
            .child(
                card()
                    .child(section_heading("About you"))
                    .child(field_label("Preferred name"))
                    .child(Input::new(&self.name).disabled(self.busy))
                    .child(muted("Optional. The assistant can use it in replies.", 12.5)),
            )
    }

    fn models_page(&self, cx: &mut Context<Self>) -> Div {
        column()
            .gap_5()
            .child(self.header(
                "Models",
                [self.action_button("save", Icon::Check, "Save", Action::Save, true, cx)],
            ))
            .children(ROLES.into_iter().enumerate().map(|(i, role)| {
                let [endpoint, model] = &self.provider_fields[i];
                card()
                    .child(
                        row()
                            .gap_3()
                            .child(
                                div()
                                    .size(px(36.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(9.))
                                    .bg(rgb(ACCENT_SOFT))
                                    .child(icon(
                                        if i == 0 { Icon::Models } else { Icon::Assistant },
                                        19.,
                                        ACCENT_TEXT,
                                    )),
                            )
                            .child(
                                column()
                                    .gap_0p5()
                                    .child(section_heading(role))
                                    .child(muted(
                                        if i == 0 {
                                            "Answers your questions"
                                        } else {
                                            "Chooses an expression when enabled in Studio"
                                        },
                                        12.5,
                                    )),
                            ),
                    )
                    .child(field_label("API endpoint").mt_1())
                    .child(Input::new(endpoint).disabled(self.busy))
                    .child(
                        row()
                            .gap_4()
                            .child(
                                column()
                                    .flex_1()
                                    .child(field_label("Model ID"))
                                    .child(Input::new(model).disabled(self.busy)),
                            )
                            .child(
                                column()
                                    .flex_1()
                                    .child(field_label("API key"))
                                    .child(Input::new(&self.keys[i]).disabled(self.busy)),
                            ),
                    )
            }))
            .child(
                row()
                    .gap_2()
                    .child(icon(Icon::Key, 15., TEXT_MUTED))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(TEXT_MUTED))
                            .child("Keys are saved in Windows Credential Manager. Leave a key blank to keep the saved key for that endpoint."),
                    ),
            )
    }

    fn updates_page(&self, cx: &mut Context<Self>) -> Div {
        let check = secondary_button("check", Some(Icon::Refresh), "Check for updates", self.busy)
            .when(!self.busy, |b| {
                b.on_click(cx.listener(|this, _, _, cx| this.check_updates(cx)))
            });
        let state = if self.update.is_some() {
            "Update available"
        } else if update::feed().is_none() {
            "Not configured"
        } else {
            "Automatic"
        };
        let mut about = card().child(
            row()
                .gap_4()
                .child(img(self.logo.clone()).size(px(48.)).rounded(px(11.)))
                .child(
                    column()
                        .gap_0p5()
                        .child(semibold("Agent", 17.))
                        .child(muted(format!("Version {}", update::CURRENT), 13.)),
                )
                .child(div().flex_1())
                .child(badge(state)),
        );
        if let Some(release) = &self.update {
            about = about
                .child(divider().my_1())
                .child(section_heading(format!("Agent {}", release.version)))
                .child(muted(
                    if release.notes.is_empty() {
                        "No release notes.".to_owned()
                    } else {
                        release.notes.clone()
                    },
                    13.5,
                ))
                .child(row().child(self.install_button("install", cx)));
        }
        column()
            .gap_5()
            .child(self.header("Updates", [check]))
            .child(about)
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(TEXT_MUTED))
                    .child("Agent checks for updates when it opens and every six hours. Updates keep your voices, settings and models."),
            )
    }
}

impl Render for Launcher {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = match self.page {
            Page::Assistant => self.assistant_page(cx),
            Page::Voice => self.voice_page(cx),
            Page::Models => self.models_page(cx),
            Page::Updates => self.updates_page(cx),
        };
        div()
            .size_full()
            .flex()
            .bg(rgb(BG_WINDOW))
            .font_family(ui::FONT)
            .text_size(px(14.))
            .text_color(rgb(TEXT_PRIMARY))
            .child(self.sidebar(cx))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .gap_0()
                    .child(
                        row()
                            .h(px(38.))
                            .flex_none()
                            .pl_3()
                            .pr_2()
                            .pt(px(6.))
                            .child(
                                div()
                                    .flex_1()
                                    .h_full()
                                    .window_control_area(WindowControlArea::Drag),
                            )
                            .child(ui::window_controls()),
                    )
                    .children(self.update_banner(cx))
                    .child(
                        div()
                            .id("page")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .pl(px(40.))
                            .pr(px(36.))
                            .pb_6()
                            .child(page),
                    ),
            )
    }
}

fn main() {
    let prefs = session::load(&session::root());
    let check = std::env::args().any(|a| a == "--check");
    let session_check = std::env::args().any(|a| a == "--check-session");
    let updated = std::env::args().any(|a| a == "--updated");
    // `--page voice` opens a specific page, e.g. for screenshots.
    let args: Vec<String> = std::env::args().collect();
    let start = match args
        .iter()
        .position(|a| a == "--page")
        .map(|i| args.get(i + 1))
    {
        Some(Some(name)) => PAGES
            .iter()
            .find(|(_, _, label)| label.eq_ignore_ascii_case(name))
            .map_or(Page::Assistant, |(page, _, _)| *page),
        _ => Page::Assistant,
    };
    Application::new().with_assets(ui::Assets).run(move |cx| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        ui::install(cx);
        let bounds = Bounds::centered(None, size(px(1080.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(900.), px(600.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Agent".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |window, cx| {
                let view = cx.new(|cx| {
                    let mut launcher = Launcher::new(prefs, updated, window, cx);
                    launcher.page = start;
                    launcher
                });
                if session_check {
                    view.update(cx, |v, cx| v.run(Action::Assistant, true, window, cx));
                } else if !check {
                    view.update(cx, |v, cx| v.watch_updates(cx));
                }
                cx.new(|cx| Root::new(view, window, cx))
            },
        )
        .expect("create Agent window");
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
