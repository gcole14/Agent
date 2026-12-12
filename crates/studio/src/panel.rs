use super::*;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::mpsc};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Preset {
    version: u8,
    pub pose: usize,
    pub reduced: bool,
    pub knobs: [f32; 8],
}
const CONTROLS: [(&str, f32, f32); 8] = [
    ("Eye size", 0.7, 1.3),
    ("Eye curve", -0.4, 0.4),
    ("Glow", 0., 1.7),
    ("Dot density", 0.55, 1.5),
    ("Saturation", 0., 1.6),
    ("Light", 0.6, 1.3),
    ("Head turn", 0., 1.2),
    ("Tempo", 0.3, 1.8),
];
impl Default for Preset {
    fn default() -> Self {
        Self {
            version: 1,
            pose: 0,
            reduced: false,
            knobs: [1., 0., 1., 1., 1., 1., 1., 1.],
        }
    }
}
fn validate(p: Preset) -> Result<Preset, String> {
    if p.version != 1
        || p.pose >= EXPRESSIONS.len()
        || p.knobs
            .iter()
            .zip(CONTROLS)
            .any(|(v, (_, lo, hi))| !(lo..=hi).contains(v))
    {
        return Err("Invalid preset. Current settings kept.".into());
    }
    Ok(p)
}
fn store(path: &Path, save: Option<Preset>) -> Result<Option<Preset>, String> {
    if let Some(p) = save {
        let data = serde_json::to_vec_pretty(&validate(p)?).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("tmp");
        fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| fs::write(&tmp, data))
            .and_then(|_| fs::rename(tmp, path))
            .map_err(|e| e.to_string())?;
        Ok(None)
    } else {
        let data = fs::read(path).map_err(|e| e.to_string())?;
        validate(
            serde_json::from_slice(&data)
                .map_err(|_| "Unreadable preset. Current settings kept.")?,
        )
        .map(Some)
    }
}
type Reply = Result<Option<Preset>, String>;

/// Allo by Josh Puckett (SIL OFL 1.1, assets/fonts/OFL.txt), matching the launcher. egui's
/// bundled fonts stay behind it for symbols and other scripts.
fn install_fonts(ctx: &egui::Context) {
    use egui::{FontData, FontFamily, TextStyle};
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        (
            "allo",
            &include_bytes!("../../../assets/fonts/Allo-Regular.otf")[..],
        ),
        (
            "allo-semibold",
            &include_bytes!("../../../assets/fonts/Allo-SemiBold.otf")[..],
        ),
    ] {
        fonts.font_data.insert(
            name.into(),
            std::sync::Arc::new(FontData::from_static(bytes)),
        );
    }
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    proportional.insert(0, "allo".into());
    let mut semibold = vec!["allo-semibold".to_owned()];
    semibold.extend(proportional.iter().skip(1).cloned());
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semibold);
    ctx.set_fonts(fonts);
    ctx.style_mut(|style| {
        if let Some(heading) = style.text_styles.get_mut(&TextStyle::Heading) {
            heading.family = FontFamily::Name("semibold".into());
        }
    });
}
pub struct Panel {
    pub assistant: crate::assistant::Assistant,
    pub state: egui_winit::State,
    pub settings: Preset,
    pub open: bool,
    pub quiet: bool,
    slot: usize,
    pending: Option<mpsc::Receiver<Reply>>,
    message: String,
}
impl Panel {
    pub fn new(w: &Window) -> Self {
        let ctx = egui::Context::default();
        ctx.set_visuals(egui::Visuals::dark());
        install_fonts(&ctx);
        Self {
            assistant: crate::assistant::Assistant::new(false, false),
            state: egui_winit::State::new(ctx, egui::ViewportId::ROOT, w, None, None, None),
            settings: Preset::default(),
            open: true,
            quiet: false,
            slot: 1,
            pending: None,
            message: String::new(),
        }
    }
    fn submit(&mut self, write: bool) {
        let path = crate::app_root().join(format!("local/look-{}.json", self.slot));
        let save = write.then_some(self.settings);
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(store(&path, save));
        });
    }
    pub fn ui(&mut self, w: &Window) -> egui::FullOutput {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => (),
                result => {
                    self.pending = None;
                    self.message = match result {
                        Ok(Ok(Some(p))) => {
                            self.settings = p;
                            "Loaded".into()
                        }
                        Ok(Ok(None)) => "Saved".into(),
                        Ok(Err(e)) => e,
                        Err(_) => "Worker stopped".into(),
                    };
                }
            }
        }
        self.assistant.update();
        let input = self.state.take_egui_input(w);
        let ctx = self.state.egui_ctx().clone();
        let out = ctx.run(input, |ctx| {
            if self.assistant.visible {
                if self.open || self.assistant.voice.is_none() {
                    self.assistant.show(ctx);
                }
                return;
            }
            if !self.open {
                return;
            }
            egui::Window::new("Agent Studio")
                .default_pos([18., 18.])
                .resizable(false)
                .collapsible(false)
                .vscroll(true)
                .max_height((ctx.screen_rect().height() - 85.).max(80.))
                .show(ctx, |ui| {
                    ui.set_width(234.);
                    if ui
                        .button(if self.assistant.voice.is_some() {
                            "Local voice (F2)"
                        } else {
                            "Try assistant demo (F2)"
                        })
                        .clicked()
                    {
                        self.assistant.toggle();
                    }
                    ui.label("EXPRESSION");
                    egui::ComboBox::from_id_salt("pose")
                        .width(224.)
                        .selected_text(name(EXPRESSIONS[self.settings.pose]))
                        .show_ui(ui, |ui| {
                            for (i, e) in EXPRESSIONS.iter().enumerate() {
                                ui.selectable_value(&mut self.settings.pose, i, name(*e));
                            }
                        });
                    ui.separator();
                    for (v, (label, lo, hi)) in self.settings.knobs.iter_mut().zip(CONTROLS) {
                        ui.add(egui::Slider::new(v, lo..=hi).text(label).fixed_decimals(2));
                    }
                    ui.checkbox(&mut self.settings.reduced, "Reduced motion");
                    ui.checkbox(&mut self.quiet, "Quiet mode (Q)")
                        .on_hover_text("Freeze idle motion and lower redraw rate");
                    ui.separator();
                    ui.add_enabled_ui(self.pending.is_none(), |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Look");
                            for i in 1..=3 {
                                if ui
                                    .selectable_value(&mut self.slot, i, i.to_string())
                                    .clicked()
                                {
                                    self.message.clear();
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.button("Save").clicked() {
                                self.submit(true);
                            }
                            if ui.button("Load").clicked() {
                                self.submit(false);
                            }
                            if ui.button("Reset").clicked() {
                                self.settings = Preset::default();
                                self.message.clear();
                            }
                        });
                    });
                    if !self.message.is_empty() {
                        ui.label(&self.message);
                    }
                    ui.small("Tab hides controls    /    Arrows change pose");
                });
        });
        self.state
            .handle_platform_output(w, out.platform_output.clone());
        out
    }
}
#[test]
fn preset_roundtrip_and_recovery() {
    let dir = std::env::temp_dir().join(format!("companion-test-{}", std::process::id()));
    let path = dir.join("look.json");
    let mut p = Preset {
        pose: 12,
        reduced: true,
        ..Default::default()
    };
    store(&path, Some(p)).unwrap();
    p.knobs[0] = 1.2;
    store(&path, Some(p)).unwrap();
    assert_eq!(store(&path, None).unwrap(), Some(p));
    p.knobs[2] = f32::NAN;
    assert!(store(&path, Some(p)).is_err());
    assert_eq!(store(&path, None).unwrap().unwrap().pose, 12);
    fs::write(&path, "{").unwrap();
    assert!(store(&path, None).is_err());
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
