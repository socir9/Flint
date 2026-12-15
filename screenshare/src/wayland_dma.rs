//! Let the compositor render into a GPU buffer. Mapping it here after Ready
//! keeps synchronous pixel readback off the compositor's display thread.
use super::Displays;
use gbm::{BufferObject, BufferObjectFlags, Device, Format, Modifier};
use std::fs::{File, OpenOptions};
use std::os::fd::AsFd;
use wayland_client::{
    event_created_child,
    protocol::{wl_buffer::WlBuffer, wl_registry::WlRegistry},
    Connection, Dispatch, EventQueue, QueueHandle,
};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1::{self as params, ZwpLinuxBufferParamsV1 as Params},
    zwp_linux_dmabuf_v1::{self as dma, ZwpLinuxDmabufV1 as Dma},
};

const XRGB: u32 = Format::Xrgb8888 as u32;

#[derive(Default)]
pub(super) struct Import {
    pub global: Option<u32>,
    linear_xrgb: bool,
    result: Option<Result<WlBuffer, ()>>,
    pending: bool,
}

impl Dispatch<Dma, ()> for Displays {
    fn event(
        state: &mut Self,
        _: &Dma,
        event: dma::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let dma::Event::Modifier {
            format: XRGB,
            modifier_hi: 0,
            modifier_lo: 0,
        } = event
        {
            state.dma.linear_xrgb = true;
        }
    }
}

impl Dispatch<Params, ()> for Displays {
    fn event(
        state: &mut Self,
        _: &Params,
        event: params::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            params::Event::Created { buffer } if state.dma.pending => {
                state.dma.result = Some(Ok(buffer));
            }
            params::Event::Created { buffer } => buffer.destroy(),
            params::Event::Failed => state.dma.result = Some(Err(())),
            _ => {}
        }
    }
    event_created_child!(Displays, Params, [params::EVT_CREATED_OPCODE => (WlBuffer, ())]);
}

struct Pixels {
    bo: BufferObject<()>,
    // Keep the render node open until the buffer has been released.
    _device: Device<File>,
}

impl Pixels {
    fn allocate(name: &str, width: u32, height: u32) -> Option<Self> {
        // Match a kernel connector by name, never open a modesetting device.
        let connector = std::fs::read_dir("/sys/class/drm")
            .ok()?
            .flatten()
            .find(|entry| {
                let filename = entry.file_name();
                let Some((card, output)) = filename.to_str().and_then(|s| s.split_once('-')) else {
                    return false;
                };
                card.starts_with("card")
                    && output == name
                    && std::fs::read_to_string(entry.path().join("enabled"))
                        .is_ok_and(|value| value.trim() == "enabled")
            })?;
        let node = std::fs::read_dir(connector.path().join("device/device/drm"))
            .ok()?
            .flatten()
            .find(|e| e.file_name().to_string_lossy().starts_with("renderD"))?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(std::path::Path::new("/dev/dri").join(node.file_name()))
            .ok()?;
        let device = Device::new(file).ok()?;
        let bo = device
            .create_buffer_object::<()>(
                width,
                height,
                Format::Xrgb8888,
                BufferObjectFlags::RENDERING | BufferObjectFlags::LINEAR,
            )
            .ok()?;
        if bo.plane_count() != 1 || bo.modifier() != Modifier::Linear || bo.stride() < width * 4 {
            return None;
        }
        // Verify read mapping before offering the buffer to the compositor.
        bo.map(0, 0, width, height, |m| {
            (m.stride() >= width * 4).then_some(())
        })
        .ok()??;
        Some(Self {
            bo,
            _device: device,
        })
    }

    fn read(&self, packed: &mut [u8]) -> bool {
        let bo = &self.bo;
        bo.map(0, 0, bo.width(), bo.height(), |m| {
            pack(
                m.buffer(),
                m.stride() as usize,
                packed,
                bo.width() as usize * 4,
            )
        })
        .unwrap_or(false)
    }
}

fn pack(src: &[u8], stride: usize, dst: &mut [u8], row: usize) -> bool {
    if stride < row || row == 0 || dst.len() % row != 0 || src.len() / stride < dst.len() / row {
        return false;
    }
    if stride == row {
        dst.copy_from_slice(&src[..dst.len()]);
    } else {
        for (out, input) in dst.chunks_exact_mut(row).zip(src.chunks_exact(stride)) {
            out.copy_from_slice(&input[..row]);
        }
    }
    true
}

pub(super) struct Target {
    pub buffer: WlBuffer,
    pixels: Pixels,
}

impl Drop for Target {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

impl Target {
    pub fn read(&self, packed: &mut [u8]) -> bool {
        self.pixels.read(packed)
    }

    pub fn create(
        queue: &mut EventQueue<Displays>,
        state: &mut Displays,
        registry: &WlRegistry,
        name: &str,
        width: u32,
        height: u32,
    ) -> Option<Self> {
        let qh = queue.handle();
        let dma = registry.bind::<Dma, _, _>(state.dma.global?, 3, &qh, ());
        queue.roundtrip(state).ok()?;
        if !state.dma.linear_xrgb {
            return None;
        }
        let pixels = Pixels::allocate(name, width, height)?;
        let bo = &pixels.bo;
        let fd = bo.fd().ok()?;
        let params = dma.create_params(&qh, ());
        params.add(fd.as_fd(), 0, bo.offset(0), bo.stride(), 0, 0);
        // Asynchronous import can fail without disconnecting the SHM fallback.
        params.create(width as i32, height as i32, XRGB, params::Flags::empty());
        state.dma.pending = true;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while state.dma.result.is_none() {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero()
                || super::paced::dispatch_for(queue, state, -1, remaining).is_none()
            {
                break;
            }
        }
        state.dma.pending = false;
        params.destroy();
        dma.destroy();
        Some(Self {
            buffer: state.dma.result.take()?.ok()?,
            pixels,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn padded_gpu_rows_never_leak_padding_into_rawvideo() {
        let mut dst = [0; 8];
        assert!(pack(
            &[1, 2, 3, 4, 99, 99, 5, 6, 7, 8, 99, 99],
            6,
            &mut dst,
            4
        ));
        assert_eq!(dst, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(!pack(&[0; 8], 6, &mut dst, 4));
        assert!(!pack(&[0; 8], 3, &mut dst, 4));
        assert!(pack(&[9; 8], 4, &mut dst, 4));
        assert_eq!(dst, [9; 8]);
    }

    #[test]
    #[ignore = "Requires FLINT_TEST_CONNECTOR on a GBM render node. Synthetic pixels only."]
    fn linear_gpu_buffer_roundtrips_synthetic_pixels() {
        let name = std::env::var("FLINT_TEST_CONNECTOR").unwrap();
        let mut pixels = Pixels::allocate(&name, 1918, 1080).unwrap();
        pixels
            .bo
            .map_mut(0, 0, 1918, 1080, |m| {
                let stride = m.stride() as usize;
                for (i, row) in m.buffer_mut().chunks_exact_mut(stride).enumerate() {
                    row[..1918 * 4].fill((i % 251) as u8);
                }
            })
            .unwrap();
        let mut packed = vec![0; 1918 * 1080 * 4];
        assert!(pixels.read(&mut packed));
        for (i, row) in packed.chunks_exact(1918 * 4).enumerate() {
            assert!(row.iter().all(|v| *v == (i % 251) as u8));
        }
    }
}
