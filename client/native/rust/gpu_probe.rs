//! Render the real Slint scene to an offscreen GPU texture, then verify/read pixels.
//! This never opens a host window or captures a desktop/device stream.
use slint::platform::femtovg_renderer::FemtoVGWGPURenderer;
use slint::platform::{Platform, Renderer, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, PhysicalSize, Window};
use std::{fs::File, io::BufWriter, rc::Rc, time::Duration};

struct GpuWindow {
    window: Window,
    renderer: FemtoVGWGPURenderer,
}
impl WindowAdapter for GpuWindow {
    fn window(&self) -> &Window {
        &self.window
    }
    fn size(&self) -> PhysicalSize {
        PhysicalSize::new(1280, 800)
    }
    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }
}
struct GpuPlatform(Rc<GpuWindow>);
impl Platform for GpuPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

pub fn run(path: &str, vendor: &str, scene: &str) -> Result<(), Box<dyn std::error::Error>> {
    if !["amd", "intel", "cpu", "any"].contains(&vendor) {
        return Err("GPU vendor must be amd, intel, cpu or any".into());
    }
    // Mesa Dozen exposes a real WSL GPU but is not Vulkan-conformance certified.
    // Only this offscreen test probe may opt into it; normal desktop selection
    // keeps WGPU's default policy and all rendering validation stays enabled.
    let experimental_adapter =
        std::env::var("ORBITCHAT_GPU_PROBE_ALLOW_EXPERIMENTAL").as_deref() == Ok("1");
    let mut flags = wgpu::InstanceFlags::default();
    if experimental_adapter {
        flags |= wgpu::InstanceFlags::ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER;
    }
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        flags,
        backends: if cfg!(windows) {
            wgpu::Backends::DX12 | wgpu::Backends::VULKAN
        } else {
            wgpu::Backends::VULKAN
        },
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    let adapter = adapters
        .into_iter()
        .find(|adapter| {
            let info = adapter.get_info();
            match vendor {
                "amd" => info.vendor == 0x1002 && info.device_type != wgpu::DeviceType::Cpu,
                "intel" => info.vendor == 0x8086 && info.device_type != wgpu::DeviceType::Cpu,
                "cpu" => info.device_type == wgpu::DeviceType::Cpu,
                _ => true,
            }
        })
        .ok_or("Requested GPU adapter is unavailable; no hardware verification was performed")?;
    let info = adapter.get_info();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))?;
    let renderer = FemtoVGWGPURenderer::new(instance, device.clone(), queue.clone())?;
    let window = Rc::new_cyclic(|weak: &std::rc::Weak<GpuWindow>| GpuWindow {
        window: Window::new(weak.clone()),
        renderer,
    });
    slint::platform::set_platform(Box::new(GpuPlatform(window.clone())))?;
    let app = crate::OrbitChat::new()?;
    crate::headless::seed(&app);
    if scene == "emoji" {
        crate::ux_scenes::apply(&app, scene);
    } else if scene != "chat" {
        return Err("GPU probe scene must be chat or emoji".into());
    }
    app.show()?;
    window.window.dispatch_event(WindowEvent::Resized {
        size: slint::LogicalSize::new(1280., 800.),
    });
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("OrbitChat isolated UI verification"),
        size: wgpu::Extent3d {
            width: 1280,
            height: 800,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // FemtoVG already encodes scene colors; an sRGB target would encode twice.
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    window.renderer.render_to_texture(&texture)?;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Synthetic UI pixel readback"),
        size: 1280 * 800 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(1280 * 4),
                rows_per_image: Some(800),
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = send.send(result);
    });
    device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: Some(Duration::from_secs(20)),
    })?;
    receive.recv_timeout(Duration::from_secs(20))??;
    let pixels = buffer.get_mapped_range(..)?;
    let canvas = app.global::<crate::Theme>().get_canvas();
    let offset = (400 * 1280 + 650) * 4;
    let expected = [canvas.red(), canvas.green(), canvas.blue()];
    if pixels[offset..offset + 3]
        .iter()
        .zip(expected)
        .any(|(actual, expected)| actual.abs_diff(expected) > 2)
    {
        return Err(
            "GPU color encoding differs from the Slint dark theme; render verification failed"
                .into(),
        );
    }
    let colors: std::collections::HashSet<_> = pixels
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    // This region contains the fixture's message text, excluding its avatars,
    // navigation and controls. A monochrome fallback cannot satisfy this oracle.
    let emoji_color_pixels = (100..350)
        .flat_map(|y| (440..1050).map(move |x| (x, y)))
        .filter(|(x, y)| {
            let offset = (y * 1280 + x) * 4;
            pixels[offset] > 180 && pixels[offset + 1] > 100 && pixels[offset + 2] < 90
        })
        .count();
    if scene == "emoji" && emoji_color_pixels < 30 {
        return Err("Message emoji rendered without their original colors".into());
    }
    let heart_color_pixels = (145..175)
        .flat_map(|y| (488..516).map(move |x| (x, y)))
        .filter(|(x, y)| {
            let offset = (y * 1280 + x) * 4;
            pixels[offset] > 170 && pixels[offset + 1] < 100 && pixels[offset + 2] < 140
        })
        .count();
    if scene == "emoji" && heart_color_pixels < 20 {
        return Err("The heart emoji was rendered by the monochrome text face".into());
    }
    if colors.len() < 100 {
        return Err("GPU scene did not render the expected UI detail".into());
    }
    let mut png = png::Encoder::new(BufWriter::new(File::create(path)?), 1280, 800);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()?.write_image_data(&pixels)?;
    drop(pixels);
    buffer.unmap();
    app.hide()?;
    println!(
        "{}",
        serde_json::json!({"renderer":"Slint FemtoVG/WGPU30","adapter":info.name,
        "vendor_id":info.vendor,"backend":format!("{:?}",info.backend),"device_type":format!("{:?}",info.device_type),
        "actual_hardware":info.device_type != wgpu::DeviceType::Cpu,
        "experimental_adapter_opt_in":experimental_adapter,
        "driver":info.driver,"driver_info":info.driver_info,
        "rendered_pixels":1280*800,"unique_colors":colors.len(),"scene":scene,
        "emoji_color_pixels":emoji_color_pixels,"heart_color_pixels":heart_color_pixels,"result":"PASS"})
    );
    Ok(())
}
