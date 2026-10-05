//! Account-owned notification rules; no message content is stored here.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    All,
    Mentions,
    None,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mute {
    pub until: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub mode: Mode,
    pub overrides: BTreeMap<String, Mode>,
    pub mutes: BTreeMap<String, Mute>,
}
impl Policy {
    pub fn mode_for(&self, scope: &str, server: Option<&str>, now: i64) -> Mode {
        let muted = |key: &str| {
            self.mutes
                .get(key)
                .is_some_and(|m| m.until.is_none_or(|until| until > now))
        };
        if muted(scope) {
            return Mode::None;
        }
        if let Some(mode) = self.overrides.get(scope) {
            return *mode;
        }
        if let Some(server) = server {
            if muted(server) {
                return Mode::None;
            }
            if let Some(mode) = self.overrides.get(server) {
                return *mode;
            }
        }
        self.mode
    }
    pub fn valid(&self) -> bool {
        self.overrides.len() <= 100
            && self.mutes.len() <= 100
            && self
                .overrides
                .keys()
                .chain(self.mutes.keys())
                .all(|k| valid_target(k))
    }
}
pub fn valid_target(key: &str) -> bool {
    key.split_once(':').is_some_and(|(kind, id)| {
        matches!(kind, "dm" | "server" | "channel") && id.parse::<uuid::Uuid>().is_ok()
    })
}
pub fn direct_mention(text: &str, username: &str) -> bool {
    if username.is_empty() {
        return false;
    }
    let text = text.to_lowercase();
    let needle = format!("@{}", username.to_lowercase());
    text.match_indices(&needle).any(|(at, _)| {
        let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.');
        let before = text[..at].chars().next_back();
        let after = text[at + needle.len()..].chars().next();
        !before.is_some_and(|c| word(c) || c == '@') && !after.is_some_and(word)
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_server_channel_hierarchy_and_timed_mutes_match_required_rules() {
        let channel = "channel:00000000-0000-0000-0000-000000000001";
        let server = "server:00000000-0000-0000-0000-000000000002";
        for global in [Mode::All, Mode::Mentions, Mode::None] {
            for parent in [Mode::All, Mode::Mentions, Mode::None] {
                for child in [Mode::All, Mode::Mentions, Mode::None] {
                    let mut p = Policy {
                        mode: global,
                        ..Default::default()
                    };
                    p.overrides.insert(server.into(), parent);
                    p.overrides.insert(channel.into(), child);
                    assert_eq!(p.mode_for(channel, Some(server), 1000), child);
                    assert_eq!(p.mode_for("other", Some(server), 1000), parent);
                    assert_eq!(p.mode_for("dm", None, 1000), global);
                    p.mutes.insert(server.into(), Mute { until: Some(2000) });
                    assert_eq!(p.mode_for(channel, Some(server), 1000), child);
                    assert_eq!(p.mode_for("other", Some(server), 1000), Mode::None);
                    assert_eq!(p.mode_for("other", Some(server), 2000), parent);
                    p.mutes.insert(channel.into(), Mute { until: None });
                    assert_eq!(p.mode_for(channel, Some(server), 3000), Mode::None);
                }
            }
        }
    }
    #[test]
    fn mention_boundaries_reject_email_prefixes_suffixes_and_username_extensions() {
        for text in ["@alice", "Hello @ALICE!", "😀 @alice, yes"] {
            assert!(direct_mention(text, "alice"));
        }
        for text in [
            "x@alice",
            ".@alice",
            "@@alice",
            "@alice2",
            "@alice_more",
            "@alice.name",
            "@aliceż",
        ] {
            assert!(!direct_mention(text, "alice"));
        }
        assert!(!direct_mention("@alice", ""));
    }
    #[test]
    fn rule_storage_rejects_unknown_targets_and_unbounded_entries() {
        let mut p = Policy::default();
        p.overrides.insert("arbitrary".into(), Mode::All);
        assert!(!p.valid());
        p.overrides.clear();
        for i in 0..101 {
            p.overrides
                .insert(format!("dm:{}", uuid::Uuid::from_u128(i)), Mode::None);
        }
        assert!(!p.valid());
    }
}
