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
