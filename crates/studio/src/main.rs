mod assistant;
mod pacing;
mod placement;
mod voice;
use pacing::{Benchmark, Mode};
use std::time::Duration;
mod panel;
use companion_core::{EXPRESSIONS, Expression};
use std::{sync::Arc, time::Instant};
use wgpu::util::DeviceExt;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowAttributes, WindowId},
};

const SHADER: &str = include_str!("face.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    size: [f32; 2],
    time: f32,
    yaw: f32,
    weights: [f32; 12],
    gaze: [f32; 2],
    pad: [f32; 2],
    knobs: [f32; 8],
    theme: [f32; 4],
}
fn surface_size(size: PhysicalSize<u32>, limit: u32) -> PhysicalSize<u32> {
    let longest = size.width.max(size.height).max(1);
    let scale = f64::from(limit.min(longest)) / f64::from(longest);
    PhysicalSize::new(
        ((size.width as f64 * scale).round() as u32).max(1),
        ((size.height as f64 * scale).round() as u32).max(1),
    )
}

struct Renderer {
    gui: egui_wgpu::Renderer,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    buffer: wgpu::Buffer,
    config: wgpu::SurfaceConfiguration,
}
impl Renderer {
    async fn new(window: Arc<Window>) -> Result<Self, String> {
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or_else(|| "no compatible GPU adapter".to_string())?;
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("studio device"),
                    required_features: wgpu::Features::empty(),
                    // The downlevel profile alone caps surfaces at 2048, even on desktop GPUs.
                    required_limits: wgpu::Limits::downlevel_defaults()
                        .using_resolution(adapter.limits()),
                    memory_hints: wgpu::MemoryHints::MemoryUsage,
                },
                None,
            )
            .await
            .map_err(|e| e.to_string())?;
        let size = surface_size(
            window.inner_size(),
            device.limits().max_texture_dimension_2d,
        );
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![format.remove_srgb_suffix()],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);
        let uniform = Uniform {
            size: [config.width as f32, config.height as f32],
            time: 0.,
            yaw: 0.,
            weights: [0.; 12],
            gaze: [0., 0.],
            pad: [0.; 2],
            knobs: panel::Preset::default().knobs,
            theme: [0.; 4],
        };
        let (pipeline, bind, buffer) = resources(&device, format, uniform);
        Ok(Self {
            gui: egui_wgpu::Renderer::new(&device, format.remove_srgb_suffix(), None, 1, false),
            surface,
            device,
            queue,
            pipeline,
            bind,
            buffer,
            config,
        })
    }
    fn draw(
        &mut self,
        viewport: Option<egui::Rect>,
        ctx: &egui::Context,
        out: egui::FullOutput,
        u: Uniform,
    ) -> Result<(), String> {
        self.queue
            .write_buffer(&self.buffer, 0, bytemuck::bytes_of(&u));
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                self.surface
                    .get_current_texture()
                    .map_err(|e| format!("reacquiring surface: {e}"))?
            }
            Err(e) => return Err(format!("surface: {e}")),
        };
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            if let Some(rect) = viewport {
                pass.set_viewport(
                    0.,
                    0.,
                    (rect.width() * out.pixels_per_point).clamp(1., self.config.width as f32),
                    (rect.height() * out.pixels_per_point).clamp(1., self.config.height as f32),
                    0.,
                    1.,
                );
            }
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: out.pixels_per_point,
        };
        let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
        for (id, delta) in &out.textures_delta.set {
            self.gui
                .update_texture(&self.device, &self.queue, *id, delta);
        }
        let cmds = self
            .gui
            .update_buffers(&self.device, &self.queue, &mut enc, &jobs, &screen);
        let overlay = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.config.format.remove_srgb_suffix()),
            ..Default::default()
        });
        {
            let mut pass = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &overlay,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.gui.render(&mut pass, &jobs, &screen);
        }
        self.queue
            .submit(cmds.into_iter().chain(Some(enc.finish())));
        for id in &out.textures_delta.free {
            self.gui.free_texture(id);
        }
        frame.present();

        Ok(())
    }
    fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width > 0 && size.height > 0 {
            let size = surface_size(size, self.device.limits().max_texture_dimension_2d);
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.device, &self.config)
        }
    }
}
fn blend(weights: &mut [f32; 12], pose: usize, dt: f32) {
    let alpha = 1. - (-dt / 0.18).exp();
    for (i, w) in weights.iter_mut().enumerate() {
        *w += (f32::from(i + 1 == pose) - *w) * alpha;
    }
}
fn fade_theme(theme: &mut [f32; 4], selected: usize, dt: f32, reduced: bool) {
    let alpha = if reduced { 1. } else { 1. - (-dt / 0.34).exp() };
    for (i, v) in theme[..2].iter_mut().enumerate() {
        *v += (f32::from(selected == i + 1) - *v) * alpha;
    }
}
struct App {
    demo_smoke: bool,
    placement: Option<placement::Placement>,
    active: Instant,
    refresh_mhz: u32,
    check_at: Instant,
    occluded: bool,
    benchmark: Option<Benchmark>,
    bench: bool,

    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    clock: f32,
    theme: [f32; 4],
    panel: Option<panel::Panel>,
    pose: usize,
    weights: [f32; 12],
    last: Instant,
    smoke: bool,
    frames: u32,
    minimized: bool,
    cursor: [f32; 2],
    gaze: [f32; 2],
    error: Option<String>,
}
impl App {
    fn new(smoke: bool) -> Self {
        let demo_smoke = std::env::args().any(|a| a == "--demo-smoke");
        let bench = std::env::args().any(|a| a == "--benchmark");
        Self {
            demo_smoke,
            active: Instant::now(),
            refresh_mhz: 60000,
            check_at: Instant::now(),
            occluded: false,
            benchmark: None,
            bench,
            placement: (!bench && !smoke && !demo_smoke).then(placement::Placement::load),
            window: None,
            renderer: None,
            clock: 0.,
            theme: [0.; 4],
            panel: None,
            pose: 0,
            weights: [0.; 12],
            last: Instant::now(),
            smoke,
            frames: 0,
            minimized: false,
            cursor: [0.; 2],
            gaze: [0.; 2],
            error: None,
        }
    }
    fn title(&self) {
        if let Some(w) = &self.window {
            w.set_title(&format!(
                "Companion Studio - {} | F2 assistant | Tab controls | R reset | F11 fullscreen | Esc exit",
                name(EXPRESSIONS[self.pose])
            ))
        }
    }
}
fn name(e: Expression) -> &'static str {
    match e {
        Expression::Calm => "Calm",
        Expression::Warm => "Warm",
        Expression::Listening => "Listening",
        Expression::Curious => "Curious",
        Expression::Thinking => "Thinking",
        Expression::Unsure => "Unsure",
        Expression::Delighted => "Delighted",
        Expression::Startled => "Startled",
        Expression::Angry => "Angry",
        Expression::Deflated => "Deflated",
        Expression::Bored => "Bored",
        Expression::Sleeping => "Sleeping",
        Expression::Sad => "Sad",
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = WindowAttributes::default()
            .with_title("Companion Studio")
            .with_inner_size(PhysicalSize::new(1280, 720));
        let attrs = match &self.placement {
            Some(place) => place.attributes(el, attrs),
            None => attrs,
        };
        let w = Arc::new(el.create_window(attrs).expect("window"));
        match pollster::block_on(Renderer::new(w.clone())) {
            Ok(r) => {
                self.renderer = Some(r);
                self.panel = Some(panel::Panel::new(&w));
                if self.demo_smoke || std::env::args().any(|a| a == "--demo") {
                    self.panel.as_mut().unwrap().assistant =
                        assistant::Assistant::new(true, self.demo_smoke);
                }
                if !self.demo_smoke && !self.bench && std::env::args().any(|a| a == "--voice") {
                    let a = &mut self.panel.as_mut().unwrap().assistant;
                    a.visible = true;
                    a.voice = Some(voice::Voice::new());
                }
                if self.bench {
                    self.benchmark = Some(Benchmark::new(&w));
                    self.panel.as_mut().unwrap().open = false;
                }
                if let Some(place) = &mut self.placement {
                    place.remember(&w);
                }
                self.window = Some(w);
                self.title()
            }
            Err(e) => {
                self.error = Some(e);
                el.exit()
            }
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if self.window.as_ref().is_none_or(|w| w.id() != id) {
            return;
        }
        let w = self.window.as_ref().unwrap();
        if matches!(
            event,
            WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::CloseRequested
        ) && let Some(place) = &mut self.placement
        {
            place.remember(w);
        }
        if matches!(
            event,
            WindowEvent::CursorMoved { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::MouseWheel { .. }
                | WindowEvent::KeyboardInput { .. }
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Focused(true)
        ) {
            let wake = self.active.elapsed() >= Duration::from_secs(4)
                || self.panel.as_ref().is_some_and(|p| p.quiet);
            self.active = Instant::now();
            if wake && !self.minimized && !self.bench {
                w.request_redraw();
            }
        }
        let panel = self.panel.as_mut().unwrap();
        if !self.smoke
            && panel.assistant.visible
            && let Some(v) = &mut panel.assistant.voice
        {
            match &event {
                WindowEvent::Focused(false) | WindowEvent::Occluded(true) => v.blur(),
                WindowEvent::CloseRequested => v.stop(),
                WindowEvent::ModifiersChanged(modifiers) => {
                    v.modifiers(modifiers.state().control_key())
                }
                WindowEvent::KeyboardInput {
                    event: key,
                    is_synthetic,
                    ..
                } if v.matches_key(&key.physical_key, &key.logical_key) => {
                    if !key.repeat && (!*is_synthetic || key.state == ElementState::Released) {
                        if key.state == ElementState::Pressed {
                            panel.open = true;
                        }
                        v.shortcut(key.state == ElementState::Pressed);
                    }
                    return;
                }
                _ => (),
            }
        }
        if let WindowEvent::KeyboardInput { event: key, .. } = &event
            && key.physical_key == PhysicalKey::Code(KeyCode::F2)
        {
            if key.state == ElementState::Pressed && !key.repeat && !self.demo_smoke {
                panel.assistant.toggle();
            }
            return;
        }
        if let WindowEvent::KeyboardInput { event: key, .. } = &event
            && (!panel.assistant.visible || panel.assistant.voice.is_some())
            && key.physical_key == PhysicalKey::Code(KeyCode::Tab)
        {
            if key.state == ElementState::Pressed && !key.repeat {
                if let Some(v) = &mut panel.assistant.voice {
                    v.blur();
                }
                panel.open = !panel.open;
            }
            return;
        }
        let response = panel
            .state
            .on_window_event(self.window.as_ref().unwrap(), &event);
        if (panel.open || panel.assistant.visible)
            && response.consumed
            && matches!(
                event,
                WindowEvent::CursorMoved { .. } | WindowEvent::KeyboardInput { .. }
            )
        {
            return;
        }
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Occluded(hidden) => {
                self.occluded = hidden;
                if !hidden {
                    self.last = Instant::now();
                    w.request_redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(r) = &mut self.renderer {
                    r.resize(w.inner_size());
                }
            }
            WindowEvent::Resized(s) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(s);
                    self.minimized = s.width == 0 || s.height == 0
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(w) = &self.window {
                    let s = w.inner_size();
                    self.cursor = [
                        (position.x / s.width.max(1) as f64 * 2. - 1.) as f32,
                        (1. - position.y / s.height.max(1) as f64 * 2.) as f32,
                    ]
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                let code = match event.physical_key {
                    PhysicalKey::Code(c) => c,
                    _ => return,
                };
                if panel.assistant.visible && !matches!(code, KeyCode::Escape | KeyCode::F11) {
                    return;
                }
                match code {
                    KeyCode::KeyQ if !event.repeat => panel.quiet = !panel.quiet,
                    KeyCode::Escape => {
                        if let Some(w) = &self.window {
                            if w.fullscreen().is_some() {
                                w.set_fullscreen(None)
                            } else {
                                el.exit()
                            }
                        }
                    }
                    KeyCode::F11 => {
                        if let Some(w) = &self.window {
                            if w.fullscreen().is_some() {
                                w.set_fullscreen(None)
                            } else {
                                w.set_fullscreen(Some(Fullscreen::Borderless(w.current_monitor())))
                            }
                        }
                    }

                    KeyCode::ArrowLeft => panel.settings.pose = (panel.settings.pose + 12) % 13,
                    KeyCode::ArrowRight => panel.settings.pose = (panel.settings.pose + 1) % 13,
                    KeyCode::KeyR => {
                        panel.settings = Default::default();
                        self.cursor = [0.; 2];
                        self.gaze = [0.; 2];
                    }
                    _ => {
                        if let Some(i) = [
                            KeyCode::Digit1,
                            KeyCode::Digit2,
                            KeyCode::Digit3,
                            KeyCode::Digit4,
                            KeyCode::Digit5,
                            KeyCode::Digit6,
                            KeyCode::Digit7,
                            KeyCode::Digit8,
                            KeyCode::Digit9,
                            KeyCode::Digit0,
                        ]
                        .iter()
                        .position(|k| *k == code)
                        {
                            panel.settings.pose = i;
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if self.minimized || self.occluded || w.is_minimized() == Some(true) {
                    return;
                }
                let dt = self.last.elapsed().as_secs_f32().min(0.1);
                self.last = Instant::now();
                let size = self.window.as_ref().unwrap().inner_size();
                let output = panel.ui(self.window.as_ref().unwrap());
                let ctx = panel.state.egui_ctx().clone();
                let viewport = panel.assistant.viewport;
                let done = panel.assistant.finished;
                let level = panel
                    .assistant
                    .voice
                    .as_ref()
                    .map_or(0., voice::Voice::level);
                let selected = if panel.assistant.visible {
                    panel
                        .assistant
                        .voice
                        .as_ref()
                        .map_or(0, |v| [1, 2, 0][v.theme()])
                } else {
                    0
                };
                let mut settings = panel.settings;
                if let Some(index) = panel.assistant.pose() {
                    settings.pose = index;
                }
                settings.reduced |= panel.quiet
                    || self
                        .benchmark
                        .as_ref()
                        .is_some_and(|b| b.mode() == Mode::Quiet);
                if settings.pose != self.pose {
                    self.pose = settings.pose;
                    self.title();
                }
                if settings.reduced {
                    self.gaze = [0.; 2];
                } else {
                    self.clock += dt * settings.knobs[7];
                }
                let target = if settings.reduced {
                    [0.; 2]
                } else {
                    self.cursor
                };
                let alpha = 1.0f32 - (-dt / 0.09f32).exp();
                self.gaze[0] += (target[0] - self.gaze[0]) * alpha;
                self.gaze[1] += (target[1] - self.gaze[1]) * alpha;
                blend(&mut self.weights, self.pose, dt);
                fade_theme(&mut self.theme, selected, dt, settings.reduced);
                let u = Uniform {
                    size: viewport
                        .map(|r| {
                            [
                                r.width().max(1.) * output.pixels_per_point,
                                r.height().max(1.) * output.pixels_per_point,
                            ]
                        })
                        .unwrap_or([size.width as f32, size.height as f32]),
                    time: if settings.reduced { 1. } else { self.clock },
                    yaw: self.gaze[0] * 0.24 * settings.knobs[6],
                    weights: self.weights,
                    gaze: self.gaze,
                    pad: [
                        f32::from(settings.reduced),
                        if settings.reduced { 0. } else { level },
                    ],
                    knobs: settings.knobs,
                    theme: self.theme,
                };
                if let Some(r) = &mut self.renderer
                    && let Err(e) = r.draw(viewport, &ctx, output, u)
                {
                    self.error = Some(e);
                    el.exit();
                    return;
                }
                if let Some(bench) = &mut self.benchmark {
                    bench.frame(self.last);
                }
                self.frames += 1;
                if done {
                    el.exit();
                }
                if self.smoke && matches!(self.frames, 10 | 20 | 30) {
                    let r = self.renderer.as_mut().unwrap();
                    let extent = match self.frames {
                        10 => PhysicalSize::new(2858, 1535),
                        20 => PhysicalSize::new(3840, 2160),
                        _ => size,
                    };
                    r.resize(extent);
                    println!(
                        "Smoke surface {}x{} (device limit {})",
                        r.config.width,
                        r.config.height,
                        r.device.limits().max_texture_dimension_2d
                    );
                }
                if self.smoke && self.frames == 20 {
                    self.panel.as_mut().unwrap().settings.pose = 11;
                }
                if self.smoke && self.frames >= 40 {
                    el.exit()
                }
            }
            _ => (),
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if el.exiting() {
            return;
        }
        let Some(w) = &self.window else { return };
        let now = Instant::now();
        if let Some(bench) = &mut self.benchmark
            && bench.advance(w)
        {
            el.exit();
            return;
        }
        if now >= self.check_at {
            self.check_at = now + Duration::from_secs(1);
            self.refresh_mhz = w
                .current_monitor()
                .and_then(|m| m.refresh_rate_millihertz())
                .unwrap_or(60000);
            if let Some(place) = &mut self.placement {
                place.check(w);
            }
        }
        let hidden = self.minimized || self.occluded || w.is_minimized() == Some(true);
        let mut mode = Mode::choose(
            hidden,
            self.panel.as_ref().is_some_and(|p| p.quiet),
            self.active.elapsed(),
        );
        if !hidden
            && let Some(b) = &self.benchmark
            && b.mode() != Mode::Suspended
        {
            mode = b.mode();
        }
        let mut wake = self.check_at;
        if let Some(interval) = mode.interval(self.refresh_mhz) {
            let next = self.last + interval;
            if now >= next {
                w.request_redraw();
            } else {
                wake = wake.min(next);
            }
        }
        el.set_control_flow(ControlFlow::WaitUntil(wake));
    }
}
fn app_root() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            exe.ancestors()
                .find(|dir| dir.ends_with("target"))?
                .parent()
                .map(std::path::Path::to_owned)
        })
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

fn main() {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let mut app = App::new(smoke);
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut app).expect("run viewer");
    if let Some(place) = &app.placement {
        place.save();
    }
    if let Some(e) = app.error {
        eprintln!("Studio failed: {e}");
        std::process::exit(1)
    }
    if app.demo_smoke && !app.panel.as_ref().is_some_and(|p| p.assistant.finished) {
        eprintln!("Demo smoke ended early");
        std::process::exit(1);
    }
    if smoke && app.frames < 40 {
        eprintln!("GPU smoke stopped after {} frames", app.frames);
        std::process::exit(1)
    }
    println!("GPU render completed: {} frames", app.frames);
}

#[cfg(test)]
mod tests {
    #[test]
    fn desktop_sizes_and_hardware_fallback() {
        for (w, h) in [(2858, 1535), (3840, 2160), (2160, 3840)] {
            let s = PhysicalSize::new(w, h);
            assert_eq!(surface_size(s, 8192), s);
        }
        assert_eq!(
            surface_size(PhysicalSize::new(8192, 4096), 4096),
            PhysicalSize::new(4096, 2048)
        );
        assert_eq!(
            surface_size(PhysicalSize::new(0, 0), 4096),
            PhysicalSize::new(1, 1)
        );
    }

    use super::*;
    #[test]
    fn expression_selection_is_five_core_presets() {
        assert_eq!(
            (0..5).map(|i| name(EXPRESSIONS[i])).collect::<Vec<_>>(),
            ["Calm", "Warm", "Listening", "Curious", "Thinking"]
        )
    }
    #[test]
    fn damped_step_is_continuous_and_bounded() {
        let mut a = [0.; 12];
        let mut b = a;
        for _ in 0..60 {
            blend(&mut a, 4, 1. / 60.);
        }
        for _ in 0..120 {
            blend(&mut b, 4, 1. / 120.);
        }
        assert!((a[3] - b[3]).abs() < 1e-5);
        blend(&mut a, 1, 0.016);
        assert!(a[0] > 0. && a[3] > 0. && a[1] == 0. && a[2] == 0.);
    }
}

fn resources(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    uniform: Uniform,
) -> (wgpu::RenderPipeline, wgpu::BindGroup, wgpu::Buffer) {
    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("frame uniform"),
        contents: bytemuck::bytes_of(&uniform),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("sculpted face WGSL"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[&layout],
        push_constant_ranges: &[],
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("viewer"),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });
    (pipeline, bind, buffer)
}
#[cfg(test)]
mod proof;
