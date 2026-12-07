//! Decode each peer image once on a worker, discard old-account completions.
use super::*;
type AvatarPixels = slint::SharedPixelBuffer<slint::Rgba8Pixel>;

pub(super) struct AvatarCache {
    generation: u64,
    requested: HashSet<PathBuf>,
    pictures: HashMap<PathBuf, slint::Image>,
    requests: std::sync::mpsc::Sender<(u64, PathBuf)>,
    results: std::sync::mpsc::Receiver<(u64, PathBuf, Option<AvatarPixels>)>,
}
impl Default for AvatarCache {
    fn default() -> Self {
        let (requests, work) = std::sync::mpsc::channel::<(u64, PathBuf)>();
        let (completed, results) = std::sync::mpsc::sync_channel(2);
        std::thread::spawn(move || {
            while let Ok((generation, path)) = work.recv() {
                let pixels = screenshare::media_types::original_image(&path)
                    .ok()
                    .map(|pixels| {
                        let mut pixels =
                            screenshare::profile_images::avatar_thumbnail(&pixels, 128);
                        let size = pixels.width();
                        let radius = size as f32 / 2.;
                        for (x, y, pixel) in pixels.enumerate_pixels_mut() {
                            let coverage = (radius + 0.5
                                - (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius))
                            .clamp(0., 1.);
                            pixel[3] = (pixel[3] as f32 * coverage).round() as u8;
                        }
                        AvatarPixels::clone_from_slice(pixels.as_raw(), size, size)
                    });
                if completed.send((generation, path, pixels)).is_err() {
                    break;
                }
            }
        });
        Self {
            generation: 0,
            requested: HashSet::new(),
            pictures: HashMap::new(),
            requests,
            results,
        }
    }
}
impl AvatarCache {
    pub(super) fn retain_contacts(&mut self, contacts: &[Contact]) {
        let paths: HashSet<_> = contacts
            .iter()
            .filter_map(|contact| contact.avatar_path.as_deref())
            .collect();
        self.requested.retain(|path| paths.contains(path.as_path()));
        self.pictures
            .retain(|path, _| paths.contains(path.as_path()));
    }

    pub(super) fn get(&mut self, path: &Path) -> Option<slint::Image> {
        if !self.requested.contains(path) {
            self.requested.insert(path.to_owned());
            let _ = self.requests.send((self.generation, path.to_owned()));
        }
        self.pictures.get(path).cloned()
    }
    pub(super) fn poll(&mut self) -> bool {
        let mut changed = false;
        for (generation, path, pixels) in self.results.try_iter() {
            if generation != self.generation || !self.requested.contains(&path) {
                continue;
            }
            if let Some(pixels) = pixels {
                self.pictures.insert(path, slint::Image::from_rgba8(pixels));
                changed = true;
            }
        }
        changed
    }
    pub(super) fn reset(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.requested.clear();
        self.pictures.clear();
    }
}
