//! Whole-file SHA-256 and S3 part MD5s from one pass, independent of read sizes.
use base64::Engine;
use md5::Md5;
use sha2::{Digest, Sha256};

pub(super) struct Fingerprint {
    whole: Sha256,
    part: Md5,
    part_size: u64,
    bytes: u64,
    parts: Vec<String>,
}
impl Fingerprint {
    pub fn new(part_size: u64) -> Self {
        assert!(part_size > 0);
        Self {
            whole: Sha256::new(),
            part: Md5::new(),
            part_size,
            bytes: 0,
            parts: Vec::new(),
        }
    }
    pub fn update(&mut self, mut data: &[u8]) {
        self.whole.update(data);
        while !data.is_empty() {
            let length = (self.part_size - self.bytes).min(data.len() as u64) as usize;
            self.part.update(&data[..length]);
            self.bytes += length as u64;
            data = &data[length..];
            if self.bytes == self.part_size {
                self.commit_part();
            }
        }
    }
    fn commit_part(&mut self) {
        self.parts
            .push(base64::engine::general_purpose::STANDARD.encode(self.part.finalize_reset()));
        self.bytes = 0;
    }
    pub fn finish(mut self) -> (String, Vec<String>) {
        if self.bytes > 0 {
            self.commit_part();
        }
        (format!("{:x}", self.whole.finalize()), self.parts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_reads_and_boundary_crossing_produce_exact_s3_part_digests() {
        let data: Vec<u8> = (0..23457).map(|n| (n % 251) as u8).collect();
        let mut hash = Fingerprint::new(8192);
        let mut offset = 0;
        for count in [13, 8191, 7, 1700, 123, 9000, 10000] {
            let end = (offset + count).min(data.len());
            hash.update(&data[offset..end]);
            offset = end;
        }
        assert_eq!(offset, data.len());
        let (whole, parts) = hash.finish();
        assert_eq!(whole, format!("{:x}", Sha256::digest(&data)));
        assert_eq!(
            parts,
            data.chunks(8192)
                .map(|part| base64::engine::general_purpose::STANDARD.encode(Md5::digest(part)))
                .collect::<Vec<_>>()
        );
    }
}
