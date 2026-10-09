pub mod audio;
pub mod pipeline;
mod processing;
pub mod rtc;
pub mod screen_policy;
pub mod sounds;
pub mod video;

#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub timestamp_us: i64,
}

impl Frame {
    pub fn validate(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.width <= 3840
            && self.height <= 2160
            && self.rgba.len() == self.width as usize * self.height as usize * 4
    }
}
