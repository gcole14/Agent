use super::*;
use wgpu::*;
#[test]
#[ignore = "requires GPU and writes local art proofs"]
fn art_proof() {
    let adapter =
        pollster::block_on(Instance::default().request_adapter(&Default::default())).unwrap();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
    let format = TextureFormat::Rgba8UnormSrgb;
    let (pipeline, bind, buffer) = resources(&device, format, bytemuck::Zeroable::zeroed());
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../captures");
    std::fs::create_dir_all(&dir).unwrap();
    let mut sheet = vec![255u8; 5 * 192 * 3 * 240 * 4];
    for (width, height, count) in [
        (192, 240, 13),
        (320, 400, 2),
        (1280u32, 720, 13),
        (720, 1280, 13),
        (256, 320, 90),
    ] {
        let size = Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let tex = device.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let stride = (width * 4).next_multiple_of(256);
        let read = device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(stride * height),
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut clip = (count > 13).then(|| {
            let mut e = png::Encoder::new(
                std::fs::File::create(dir.join("motion.png")).unwrap(),
                width,
                height,
            );
            e.set_color(png::ColorType::Rgba);
            e.set_animated(count as u32, 0).unwrap();
            e.set_frame_delay(1, 30).unwrap();
            e.write_header().unwrap()
        });
        let mut weights = [0.; 12];
        for frame in 0..count {
            let t = frame as f32 / 30.;
            let mut u: Uniform = bytemuck::Zeroable::zeroed();
            u.knobs = panel::Preset::default().knobs;
            u.size = [width as f32, height as f32];
            u.time = if count == 13 { 1. } else { 3.6 + t };
            if count == 13 {
                blend(&mut weights, frame, 10.);
            } else {
                blend(
                    &mut weights,
                    match frame {
                        0..=15 => 3,
                        16..=53 => 1,
                        _ => 0,
                    },
                    1. / 30.,
                );
            }
            u.weights = weights;
            if width == 320 {
                u.theme[frame] = 1.;
                u.weights = [0.; 12];
                u.time = 1.;
            }
            u.yaw = if count == 13 || width == 320 {
                0.
            } else {
                0.21 * (t * std::f32::consts::TAU / 3.).sin()
            };
            queue.write_buffer(&buffer, 0, bytemuck::bytes_of(&u));
            let view = tex.create_view(&Default::default());
            let mut enc = device.create_command_encoder(&Default::default());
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
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &bind, &[]);
                pass.draw(0..3, 0..1);
            }

            enc.copy_texture_to_buffer(
                tex.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: &read,
                    layout: TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: None,
                    },
                },
                size,
            );
            queue.submit(Some(enc.finish()));
            read.slice(..).map_async(MapMode::Read, |r| r.unwrap());
            device.poll(Maintain::Wait);
            let pixels: Vec<u8> = read
                .slice(..)
                .get_mapped_range()
                .chunks(stride as usize)
                .flat_map(|r| r[..width as usize * 4].iter().copied())
                .collect();
            read.unmap();
            if width == 192 {
                let col = frame % 5;
                let row = frame / 5;
                for (line, src) in pixels.chunks(192 * 4).enumerate() {
                    let offset =
                        ((row * 240 + line) * 960 + col * 192 + if row == 2 { 192 } else { 0 }) * 4;
                    sheet[offset..offset + src.len()].copy_from_slice(src);
                }
            }
            let mut ink = 0;
            for (index, rgba) in pixels.as_chunks::<4>().0.iter().enumerate() {
                if rgba[..3].iter().any(|&c| c < 240) {
                    ink += 1;
                    let x = index as u32 % width;
                    let y = index as u32 / width;
                    assert!(
                        x > 0 && x < width - 1 && y > 0 && y < height - 1,
                        "clipped at frame {frame}"
                    );
                }
            }
            assert!(ink > width * height / 20, "missing character");
            if let Some(writer) = clip.as_mut() {
                writer.write_image_data(&pixels).unwrap();
            }

            let file = std::fs::File::create(dir.join(format!("{width}-{frame:02}.png"))).unwrap();
            let mut encoder = png::Encoder::new(file, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&pixels)
                .unwrap();
        }
    }
    let mut encoder = png::Encoder::new(
        std::fs::File::create(dir.join("expressions.png")).unwrap(),
        960,
        720,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&sheet)
        .unwrap();
}
