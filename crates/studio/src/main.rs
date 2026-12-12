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

const SHADER: &str = r#"
struct U { size: vec2<f32>, time: f32, yaw: f32, pose: f32, gaze: vec2<f32>, pad: f32 };
@group(0) @binding(0) var<uniform> u: U;
struct Out { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i:u32)->Out {
 var p=array<vec2<f32>,3>(vec2(-1.,-1.),vec2(3.,-1.),vec2(-1.,3.)); var o:Out;
 o.pos=vec4(p[i],0.,1.); o.uv=p[i]; return o;
}
fn ellipsoid(ro:vec3<f32>, rd:vec3<f32>, c:vec3<f32>, r:vec3<f32>)->f32 {
 let o=(ro-c)/r; let d=rd/r; let b=dot(o,d); let h=b*b-dot(o,o)+1.; if(h<0.) {return -1.;} return -b-sqrt(h);
}
fn smoothcircle(p:vec2<f32>, r:vec2<f32>)->f32 { return length(p/r); }
@fragment fn fs(i:Out)->@location(0) vec4<f32> {
 let aspect=u.size.x/u.size.y; let uv=vec2(i.uv.x*aspect,i.uv.y);
 let bg=vec3(0.985,0.978,0.956); let ca=cos(-u.yaw); let sa=sin(-u.yaw); let ro=vec3(0.,0.,3.25); let rd0=normalize(vec3(uv*1.48, -1.75)); let rd=vec3(ca*rd0.x-sa*rd0.z,rd0.y,sa*rd0.x+ca*rd0.z); let phase=clamp(u.pose,0.,4.);
 let bob=sin(u.time*1.15)*0.012;
 let headc=vec3(0.,0.13+bob,0.); let radii=vec3(0.55,0.77,0.48);
 let t=ellipsoid(ro,rd,headc,radii); let tn=ellipsoid(ro,rd,vec3(0.,-0.78+bob,0.),vec3(0.235,0.45,0.25));
 var col=bg; var depth=100.; var hp=vec3(0.);
 if(t>0.) {depth=t; hp=ro+rd*t; let n=normalize((hp-headc)/(radii*radii));
   let s=hp/radii; let light=normalize(vec3(-0.45,0.65,1.)); let diffuse=0.62+0.38*max(dot(n,light),0.);
   let c0=mix(vec3(0.71,0.57,0.28),vec3(0.48,0.29,0.83),smoothstep(0.,4.,phase));
   let c1=mix(vec3(0.49,0.79,0.13),vec3(0.18,0.76,0.92),smoothstep(0.,4.,phase));
   let c2=mix(vec3(0.65,0.40,0.27),vec3(0.65,0.26,0.87),smoothstep(0.,4.,phase));
   let f0=exp(-dot((s-vec3(-0.5,0.18,0.35)),(s-vec3(-0.5,0.18,0.35)))*2.1);
   let f1=exp(-dot((s-vec3(0.46,-0.1,0.5)),(s-vec3(0.46,-0.1,0.5)))*2.4);
   let f2=exp(-dot((s-vec3(0.05,-0.72,0.3)),(s-vec3(0.05,-0.72,0.3)))*2.);
   col=mix(vec3(0.40,0.53,0.55),c0,f0*0.85); col=mix(col,c1,f1*0.85); col=mix(col,c2,f2*0.68);
   col*=diffuse; col+=vec3(0.16,0.19,0.23)*pow(1.-max(dot(n,normalize(ro-hp)),0.),3.);
   let grid=fract((atan2(hp.z,hp.x)*vec2(20.,1.)+vec2(hp.y*55.,0.))*vec2(1.,1.));
   let cell=vec2(atan2(hp.z,hp.x)*18.,hp.y*39.); let local=abs(fract(cell)-0.5);
   let dotmask=1.-smoothstep(0.13,0.20,length(local)); let region=smoothstep(0.24,0.9,abs(hp.x/radii.x))*0.68+smoothstep(0.22,0.75,abs(hp.y/radii.y))*0.28;
   col=mix(col,vec3(0.83,0.95,1.),dotmask*region*0.47);
   // Curved, attached eye marks on the front of the ellipsoid.
   let ex=abs(hp.x-0.145-u.gaze.x*0.09); let ey=hp.y-(0.12+u.gaze.y*0.035);
   let eyeY=abs((ey)/(0.060+0.)); let eyeX=abs(ex)/0.058;
   let eye=1.-smoothstep(0.84,1.04,length(vec2(eyeX,eyeY)));
   let ex2=abs(hp.x+0.145-u.gaze.x*0.09); let eye2=1.-smoothstep(0.84,1.04,length(vec2(ex2/0.058,eyeY)));
   let openness=select(0.74,1.,phase>1.5); let lids=smoothstep(openness,openness+0.08,eyeY);
   let eyes=max(eye,eye2)*(1.-lids*0.8)*smoothstep(0.44,0.49,hp.z);
   let glow=exp(-pow(ex/0.17,2.)-pow(ey/0.13,2.))* 0.30;
   col=col*(1.-eyes)+vec3(1.)*eyes+vec3(0.65,0.82,1.)*glow;
 }
 if(tn>0. && tn<depth) { let p=ro+rd*tn; let n=normalize((p-vec3(0.,-0.78+bob,0.))/vec3(0.235*0.235,0.45*0.45,0.25*0.25)); let l=0.70+0.3*max(dot(n,normalize(vec3(-0.45,0.65,1.))),0.); col=mix(vec3(0.38,0.63,0.60),vec3(0.63,0.43,0.72),smoothstep(-0.25,0.2,p.x))*l; }
 let vignette=1.-0.035*dot(uv,uv); return vec4(col*vignette,1.);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    size: [f32; 2],
    time: f32,
    yaw: f32,
    pose: f32,
    align: u32,
    gaze: [f32; 2],
    pad: f32,
    tail: u32,
}
struct Renderer {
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
                    required_limits: wgpu::Limits::downlevel_defaults(),
                    memory_hints: wgpu::MemoryHints::MemoryUsage,
                },
                None,
            )
            .await
            .map_err(|e| e.to_string())?;
        let size = window.inner_size();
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
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);
        let uniform = Uniform {
            size: [config.width as f32, config.height as f32],
            time: 0.,
            yaw: 0.,
            pose: 0.,
            align: 0,
            gaze: [0., 0.],
            pad: 0.,
            tail: 0,
        };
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
        Ok(Self {
            surface,
            device,
            queue,
            pipeline,
            bind,
            buffer,
            config,
        })
    }
    fn draw(&mut self, w: &Window, u: Uniform) -> Result<(), String> {
        self.queue
            .write_buffer(&self.buffer, 0, bytemuck::bytes_of(&u));
        let frame = self
            .surface
            .get_current_texture()
            .map_err(|e| format!("surface: {e}"))?;
        let view = frame.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.98,
                            g: 0.97,
                            b: 0.94,
                            a: 1.,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(Some(enc.finish()));
        frame.present();
        let _ = w;
        Ok(())
    }
    fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width > 0 && size.height > 0 {
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.device, &self.config)
        }
    }
}
struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    start: Instant,
    pose: usize,
    pose_blend: f32,
    smoke: bool,
    frames: u32,
    minimized: bool,
    cursor: [f32; 2],
    gaze: [f32; 2],
    error: Option<String>,
}
impl App {
    fn new(smoke: bool) -> Self {
        Self {
            window: None,
            renderer: None,
            start: Instant::now(),
            pose: 0,
            pose_blend: 0.,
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
                "Companion Studio — {} | 1–5 expression · R reset · F11 fullscreen · Esc exit",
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
        _ => "Calm",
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
        let w = Arc::new(el.create_window(attrs).expect("window"));
        match pollster::block_on(Renderer::new(w.clone())) {
            Ok(r) => {
                self.renderer = Some(r);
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
        match event {
            WindowEvent::CloseRequested => el.exit(),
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
                match code {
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
                    KeyCode::Digit1 => {
                        self.pose = 0;
                        self.title()
                    }
                    KeyCode::Digit2 => {
                        self.pose = 1;
                        self.title()
                    }
                    KeyCode::Digit3 => {
                        self.pose = 2;
                        self.title()
                    }
                    KeyCode::Digit4 => {
                        self.pose = 3;
                        self.title()
                    }
                    KeyCode::Digit5 => {
                        self.pose = 4;
                        self.title()
                    }
                    KeyCode::KeyR => {
                        self.pose = 0;
                        self.gaze = [0.; 2];
                        self.title()
                    }
                    _ => (),
                }
            }
            WindowEvent::RedrawRequested => {
                if self.minimized {
                    return;
                }
                let dt = self.start.elapsed().as_secs_f32().min(60.);
                let size = self.window.as_ref().unwrap().inner_size();
                let target = [self.cursor[0] * 0.11, self.cursor[1] * 0.08];
                let alpha = 1.0f32 - (-1.0f32 / 60.0f32 / 0.09f32).exp();
                self.gaze[0] += (target[0] - self.gaze[0]) * alpha;
                self.gaze[1] += (target[1] - self.gaze[1]) * alpha;
                let pose_alpha = 1.0f32 - (-1.0f32 / 60.0f32 / 0.18f32).exp();
                self.pose_blend += (self.pose as f32 - self.pose_blend) * pose_alpha;
                let u = Uniform {
                    size: [size.width as f32, size.height as f32],
                    time: dt,
                    yaw: self.gaze[0],
                    pose: self.pose_blend,
                    align: 0,
                    gaze: self.gaze,
                    pad: 0.,
                    tail: 0,
                };
                if let Some(r) = &mut self.renderer
                    && let Err(e) = r.draw(self.window.as_ref().unwrap(), u)
                {
                    self.error = Some(e);
                    el.exit();
                    return;
                }
                self.frames += 1;
                if self.smoke && self.frames == 20 {
                    self.pose = (self.pose + 1) % 5;
                    self.title()
                }
                if self.smoke && self.frames >= 40 {
                    el.exit()
                }
            }
            _ => (),
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.minimized {
            el.set_control_flow(ControlFlow::Wait)
        } else {
            el.set_control_flow(ControlFlow::Poll);
            if let Some(w) = &self.window {
                w.request_redraw()
            }
        }
    }
}
fn main() {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let mut app = App::new(smoke);
    let event_loop = EventLoop::new().expect("event loop");
    event_loop.run_app(&mut app).expect("run viewer");
    if let Some(e) = app.error {
        eprintln!("GPU smoke failed: {e}");
        std::process::exit(1)
    }
    if smoke && app.frames < 40 {
        eprintln!("GPU smoke stopped after {} frames", app.frames);
        std::process::exit(1)
    }
    println!("GPU render completed: {} frames", app.frames);
}

#[cfg(test)]
mod tests {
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
        let mut x = 0.0f32;
        let a = 1.0f32 - (-1.0f32 / 60.0f32 / 0.09f32).exp();
        x += (1. - x) * a;
        assert!(x > 0. && x < 1.);
        let prev = x;
        x += (1. - x) * a;
        assert!(x > prev && x < 1.);
        let long = (600.0f32).min(60.);
        assert_eq!(long, 60.);
    }
}
