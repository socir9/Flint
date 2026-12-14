#[derive(Clone, Copy)]
pub enum Codec {
    H264,
    Hevc,
    Av1,
}
impl Codec {
    pub fn setting(value: &str) -> Result<Self, String> {
        match value {
            "h264" | "vp9" => Ok(Self::H264),
            "hevc" | "h265" => Ok(Self::Hevc),
            "av1" => Ok(Self::Av1),
            _ => Err("Invalid video codec.".into()),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::H264 => "h264",
            Self::Hevc => "h265",
            Self::Av1 => "av1",
        }
    }
}
