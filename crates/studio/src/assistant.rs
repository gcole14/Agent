use companion_core::{EXPRESSIONS, Phase, script::Script};
use egui::{Color32, RichText};
use std::time::{Duration, Instant};

pub struct Assistant {
    pub voice: Option<crate::voice::Voice>,
    pub visible: bool,
    pub script: Script,
    pub viewport: Option<egui::Rect>,
    input: String,
    fail: bool,
    epoch: Instant,
    started: Duration,
    replay: bool,
    pub finished: bool,
    waiting_since: Option<Duration>,
    working_frames: u32,
    speaking_frames: u32,
    last_work: Duration,
    max_gap: Duration,
}
impl Assistant {
    pub fn new(visible: bool, replay: bool) -> Self {
        Self {
            visible,
            voice: None,
            script: Script::default(),
            viewport: None,
            input: String::from("Review the animation presets on Friday."),
            fail: false,
            epoch: Instant::now(),
            started: Duration::ZERO,
            replay,
            finished: false,
            waiting_since: None,
            working_frames: 0,
            speaking_frames: 0,
            last_work: Duration::ZERO,
            max_gap: Duration::ZERO,
        }
    }
    pub fn pose(&self) -> Option<usize> {
        if self.visible
            && let Some(v) = &self.voice
        {
            return v.pose().or(Some(0));
        }
        (self.visible && self.script.view.phase != Phase::Idle).then(|| {
            EXPRESSIONS
                .iter()
                .position(|e| *e == self.script.view.expression())
                .unwrap()
        })
    }
    pub fn toggle(&mut self) {
        if !self.script.busy() {
            if let Some(v) = &mut self.voice {
                v.stop();
            }
            self.visible = !self.visible;
        }
    }
    fn start(&mut self, now: Duration) {
        self.script.start(self.input.trim(), self.fail, now);
        self.started = now;
    }
    pub fn update(&mut self) {
        self.viewport = None;
        if let Some(v) = &mut self.voice {
            v.update();
            return;
        }
        let now = self.epoch.elapsed();
        if self.replay && self.script.view.run == 0 {
            self.start(now);
        }
        self.script.tick(now);
        if !self.replay {
            return;
        }
        let elapsed = now - self.started;
        assert!(elapsed < Duration::from_secs(28), "demo timed out");
        match self.script.view.phase {
            Phase::Working if self.waiting_since.is_none() => {
                self.max_gap = self.max_gap.max(elapsed - self.last_work);
                self.last_work = elapsed;
                self.working_frames += 1;
            }
            Phase::Waiting => {
                let first = *self.waiting_since.get_or_insert(now);
                assert!(elapsed >= Duration::from_secs(15));
                if now - first >= Duration::from_secs(1) {
                    self.script.decide(self.script.view.run, true, now);
                }
            }
            Phase::Speaking => self.speaking_frames += 1,
            Phase::Completed if !self.finished => {
                assert!(
                    self.working_frames > 100
                        && self.speaking_frames > 0
                        && self.waiting_since.is_some()
                        && self.max_gap < Duration::from_secs(1)
                );
                println!(
                    "Demo complete. {} working frames, max gap {:?}, {} silent speech frames. {}",
                    self.working_frames, self.max_gap, self.speaking_frames, self.script.result
                );
                self.finished = true;
            }
            _ => (),
        }
    }
    pub fn show(&mut self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let fill = egui::Color32::from_rgb(245, 247, 251);
        let frame = egui::Frame::new().fill(fill).inner_margin(16.);
        if screen.width() > 680. {
            egui::SidePanel::right("task")
                .resizable(false)
                .exact_width(310.)
                .frame(frame)
                .show(ctx, |ui| self.card(ui));
        } else {
            egui::TopBottomPanel::bottom("task compact")
                .resizable(false)
                .exact_height(screen.height() * 0.49)
                .frame(frame)
                .show(ctx, |ui| self.card(ui));
        }
        self.viewport = Some(ctx.available_rect());
    }
    fn card(&mut self, ui: &mut egui::Ui) {
        if let Some(v) = &mut self.voice {
            egui::ScrollArea::vertical().show(ui, |ui| {
                v.ui(ui, &mut self.input);
                ui.small("F2 switches between voice and studio.");
            });
            return;
        }
        let now = self.epoch.elapsed();
        let phase = self.script.view.phase;
        let run = self.script.view.run;
        let busy = self.script.busy();
        let accent = Color32::from_rgb(55, 73, 167);
        ui.spacing_mut().item_spacing = egui::vec2(8., 8.);
        ui.horizontal(|ui| {
            ui.label(RichText::new("OFFLINE DEMO").strong().color(accent));
            if busy && ui.button("Stop").clicked() {
                self.script.cancel(run);
            }
            if !busy && !self.replay && ui.button("Studio (F2)").clicked() {
                self.visible = false;
            }
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt(("details", run, phase as u8))
            .show(ui, |ui| {
                ui.heading(match phase {
                    Phase::Idle => "New project note",
                    Phase::Working if self.script.view.summary.is_empty() => "Preparing preview",
                    Phase::Working => "Preparing note",
                    Phase::Waiting => "Review draft",
                    Phase::Speaking => "Simulated speech",
                    Phase::Completed => "Demo complete",
                    Phase::Failed => "Demo failed",
                    Phase::Cancelled => "Stopped",
                    Phase::Listening => "Listening",
                });
                ui.small("Scripted example. No files, audio or network.");
                if phase != Phase::Idle {
                    ui.label(
                        RichText::new(format!(
                            "{}  /  {}",
                            self.script.view.app, self.script.view.project
                        ))
                        .strong(),
                    );
                    if !self.script.view.summary.is_empty() {
                        ui.label(&self.script.view.summary);
                    }
                    if phase == Phase::Waiting {
                        ui.horizontal(|ui| {
                            if ui
                                .button(RichText::new("Approve demo").color(accent).strong())
                                .clicked()
                            {
                                self.script.decide(run, true, now);
                            }
                            if ui.button("Decline").clicked() {
                                self.script.decide(run, false, now);
                            }
                        });
                    } else if phase == Phase::Working {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("{} s since start", (now - self.started).as_secs()));
                        });
                    }
                    if !self.script.result.is_empty() {
                        ui.label(&self.script.result);
                    }
                    ui.separator();
                    ui.small("ACTIVITY");
                    for item in self.script.log.iter().rev() {
                        ui.label(item);
                    }
                }
                if !busy {
                    ui.add_space(6.);
                    ui.label("Note text");
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.input)
                            .desired_width(f32::INFINITY)
                            .char_limit(240),
                    );
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.checkbox(&mut self.fail, "Simulate a failure");
                    let ready = !self.input.trim().is_empty();
                    if ui
                        .add_enabled(
                            ready,
                            egui::Button::new("Prepare draft  (15 s)")
                                .min_size(egui::vec2(160., 32.)),
                        )
                        .clicked()
                        || (ready && enter)
                    {
                        self.start(now);
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waiting_keeps_approval_visible_in_both_layouts() {
        let ctx = egui::Context::default();
        let mut a = Assistant::new(true, false);
        a.start(Duration::ZERO);
        a.script.tick(Duration::from_secs(15));
        a.toggle();
        assert!(a.visible);
        assert_eq!(
            EXPRESSIONS[a.pose().unwrap()],
            companion_core::Expression::Curious
        );
        for (width, height) in [(900., 540.), (400., 750.)] {
            let size = egui::vec2(width, height);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| a.show(ctx));
            let rect = a.viewport.unwrap();
            assert!(rect.width() > 200. && rect.height() > 200.);
            assert_eq!(rect.width() < width, width > 680.);
            assert_eq!(rect.height() < height, width <= 680.);
        }
    }
}
