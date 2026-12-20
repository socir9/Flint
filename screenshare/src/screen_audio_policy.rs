use std::collections::{HashMap, HashSet, VecDeque};
pub const SAMPLES: usize = 480 * 2; // 10 ms, stereo, 48 kHz
#[derive(Clone, Debug)]
pub struct Process {
    pub parent: u32,
    pub name: String,
}
pub fn private_app(name: &str) -> bool {
    let name = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .to_ascii_lowercase();
    matches!(
        name.as_str(),
        "flint"
            | "flint.exe"
            | "screenshare"
            | "screenshare.exe"
            | "orbitchat"
            | "orbitchat.exe"
            | "orbitchat-rust"
            | "element"
            | "element.exe"
            | "element-desktop"
            | "element-desktop.exe"
    )
}
pub fn excluded(pid: u32, own: u32, processes: &HashMap<u32, Process>) -> bool {
    let mut current = pid;
    let mut seen = HashSet::new();
    loop {
        if current == own {
            return true;
        }
        if current == 0 {
            return false;
        }
        if !seen.insert(current) {
            return true;
        }
        let Some(process) = processes.get(&current) else {
            return current == pid;
        };
        if private_app(&process.name) {
            return true;
        }
        current = process.parent;
    }
}
#[cfg(any(windows, test))]
fn descendant(mut pid: u32, ancestor: u32, processes: &HashMap<u32, Process>) -> bool {
    let mut seen = HashSet::new();
    while pid != 0 && seen.insert(pid) {
        if pid == ancestor {
            return true;
        }
        let Some(process) = processes.get(&pid) else {
            break;
        };
        pid = process.parent;
    }
    false
}
// WASAPI include-tree must not cover an excluded descendant or another capture.
#[cfg(any(windows, test))]
pub fn roots(owners: &[u32], own: u32, processes: &HashMap<u32, Process>) -> Vec<u32> {
    let allowed: HashSet<_> = owners
        .iter()
        .copied()
        .filter(|pid| {
            !excluded(*pid, own, processes)
                && !processes.keys().any(|child| {
                    excluded(*child, own, processes) && descendant(*child, *pid, processes)
                })
        })
        .collect();
    let mut roots: Vec<_> = allowed
        .iter()
        .copied()
        .filter(|pid| {
            !allowed
                .iter()
                .any(|other| other != pid && descendant(*pid, *other, processes))
        })
        .collect();
    roots.sort_unstable();
    roots
}
// A relative sleep adds scheduler overshoot to every 10 ms block.
// Stay on the sample clock, but never replay a long stall in a burst.
pub struct MixClock(std::time::Instant);

impl MixClock {
    pub fn new(now: std::time::Instant) -> Self {
        Self(now)
    }

    pub fn advance(&mut self, now: std::time::Instant) -> std::time::Duration {
        const STEP: std::time::Duration = std::time::Duration::from_millis(10);
        self.0 += STEP;
        if now.saturating_duration_since(self.0) >= STEP * 2 {
            self.0 = now;
        }
        self.0.saturating_duration_since(now)
    }
}

#[derive(Default)]
pub struct StreamPcm {
    pub samples: VecDeque<i16>,
    primed: bool,
}

impl StreamPcm {
    pub fn ready(&mut self) -> Option<&mut VecDeque<i16>> {
        // Keep two spare blocks for up to 20 ms of packet delivery jitter.
        // Never pad a partial stereo block with silence and split it in time.
        if self.samples.len() < SAMPLES {
            self.primed = false;
        } else if self.samples.len() >= 3 * SAMPLES {
            self.primed = true;
        }
        self.primed.then_some(&mut self.samples)
    }
}

pub fn mix<'a>(inputs: impl Iterator<Item = &'a mut VecDeque<i16>>) -> Vec<i16> {
    let mut sums = vec![0i64; SAMPLES];
    for input in inputs {
        while input.len() > SAMPLES * 4 {
            input.drain(..SAMPLES);
        }
        for sum in &mut sums {
            *sum += input.pop_front().unwrap_or(0) as i64;
        }
    }
    sums.into_iter()
        .map(|v| v.clamp(i16::MIN as i64, i16::MAX as i64) as i16)
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excludes_private_trees_and_never_double_captures_children() {
        let p = [
            (1, 0, "init"),
            (10, 1, "renamed-client"),
            (11, 10, "pw-cat"),
            (20, 1, "Element.exe"),
            (21, 20, "renderer"),
            (30, 1, "game.exe"),
            (31, 30, "audio.exe"),
            (40, 1, "elementary.exe"),
        ]
        .into_iter()
        .map(|(id, parent, name)| {
            (
                id,
                Process {
                    parent,
                    name: name.into(),
                },
            )
        })
        .collect();
        assert_eq!(roots(&[10, 11, 20, 21, 30, 31, 40, 99], 10, &p), [30, 40]);
        assert!(!private_app("elementary.exe"));
        assert!(private_app("C:\\Apps\\ELEMENT.EXE"));
    }
    #[test]
    fn does_not_include_a_tree_containing_a_private_application() {
        let p = [
            (
                1,
                Process {
                    parent: 0,
                    name: "launcher".into(),
                },
            ),
            (
                2,
                Process {
                    parent: 1,
                    name: "element".into(),
                },
            ),
        ]
        .into();
        assert!(roots(&[1, 2], 99, &p).is_empty());
    }
    #[test]
    fn delayed_wakeups_do_not_accumulate_sample_loss() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut clock = MixClock::new(start);
        let mut now = start;
        let mut input = StreamPcm::default();
        let mut next = 1;
        for tick in 0..1000 {
            let produced = (now - start).as_millis() / 10 + 1;
            while next <= produced {
                input
                    .samples
                    .extend(std::iter::repeat_n(next as i16, SAMPLES));
                next += 1;
            }
            assert_eq!(mix(input.ready().into_iter())[0], (tick - 1).max(0));
            now += clock.advance(now) + Duration::from_micros(500);
        }
        now += Duration::from_secs(2);
        assert!(clock.advance(now).is_zero());
        assert_eq!(clock.advance(now), Duration::from_millis(10));
    }

    #[test]
    fn stereo_blocks_survive_split_and_batched_delivery() {
        let mut input = StreamPcm::default();
        input.samples.extend([1; SAMPLES / 2]);
        assert!(input.ready().is_none());
        input.samples.extend([2; SAMPLES / 2]);
        assert!(input.ready().is_none());
        input.samples.extend([3; SAMPLES]);
        assert!(input.ready().is_none());
        input.samples.extend([4; SAMPLES]);
        let block = mix(input.ready().into_iter());
        assert_eq!(block[..SAMPLES / 2], [1; SAMPLES / 2]);
        assert_eq!(block[SAMPLES / 2..], [2; SAMPLES / 2]);
        assert_eq!(mix(input.ready().into_iter()), vec![3; SAMPLES]);
        assert_eq!(mix(input.ready().into_iter()), vec![4; SAMPLES]);
        assert!(input.ready().is_none());
    }

    #[test]
    fn loopback_delivery_jitter_preserves_continuous_stereo() {
        let mut input = StreamPcm::default();
        let mut next = 1i16;
        let mut heard = 0;
        for blocks in [1, 1, 1, 1, 0, 0, 3, 1].into_iter().cycle().take(800) {
            for _ in 0..blocks {
                input
                    .samples
                    .extend([next, -next].into_iter().cycle().take(SAMPLES));
                next += 1;
            }
            let pcm = mix(input.ready().into_iter());
            if heard == 0 && pcm[0] == 0 {
                continue;
            }
            heard += 1;
            assert_eq!(&pcm[..2], &[heard, -heard]);
        }
        assert!(heard >= 798);
    }

    #[test]
    fn mixes_without_wraparound_and_bounds_stale_audio() {
        let mut a = VecDeque::from(vec![30000; SAMPLES]);
        let mut b = a.clone();
        assert_eq!(mix([&mut a, &mut b].into_iter()), vec![32767; SAMPLES]);
        let mut stale = VecDeque::from(vec![5; SAMPLES * 10]);
        mix([&mut stale].into_iter());
        assert_eq!(stale.len(), SAMPLES * 3);
        assert_eq!(mix(std::iter::empty()), vec![0; SAMPLES]);
    }
}
