//! Plaintext device-local drafts, owned by account and conversation. No server sync.
use crate::network::models::Scope;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};
use uuid::Uuid;
const MAX_BYTES: u64 = 24 * 1024 * 1024;
#[derive(Clone, Serialize, Deserialize)]
struct Draft {
    scope: Scope,
    text: String,
    /// Already uploaded objects only; never local paths, signed URLs or tokens.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    uploads: Vec<Uuid>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Account {
    id: Uuid,
    drafts: Vec<Draft>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct DraftStore {
    version: u8,
    accounts: Vec<Account>,
    #[serde(skip)]
    corrupt: bool,
}
impl Default for DraftStore {
    fn default() -> Self {
        Self {
            version: 1,
            accounts: Vec::new(),
            corrupt: false,
        }
    }
}
impl DraftStore {
    pub fn load(path: &Path) -> io::Result<Self> {
        let file = match fs::File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        if fs::symlink_metadata(path)?.file_type().is_symlink() {
            return Err(io::Error::other("Draft links are not allowed"));
        }
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        let parsed = serde_json::from_slice::<Self>(&bytes)
            .ok()
            .filter(|s| bytes.len() as u64 <= MAX_BYTES && s.valid());
        Ok(parsed.unwrap_or(Self {
            corrupt: true,
            ..Self::default()
        }))
    }
    fn valid(&self) -> bool {
        if self.version != 1 || self.accounts.len() > 8 {
            return false;
        }
        let mut ids = std::collections::HashSet::new();
        self.accounts.iter().all(|a| {
            let mut scopes = std::collections::HashSet::new();
            ids.insert(a.id)
                && a.drafts.len() <= 100
                && a.drafts.iter().all(|d| {
                    let mut uploads = std::collections::HashSet::new();
                    scopes.insert(d.scope)
                        && (!d.text.is_empty() || !d.uploads.is_empty())
                        && d.text.chars().count() <= 4000
                        && d.uploads.len() <= 10
                        && d.uploads.iter().all(|id| uploads.insert(*id))
                })
        })
    }
    pub fn save(&mut self, path: &Path) -> io::Result<()> {
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other("Draft path needs a parent"))?;
        fs::create_dir_all(parent)?;
        if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(io::Error::other("Draft links are not allowed"));
        }
        let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(&mut temporary, self)?;
        temporary.flush()?;
        temporary.as_file().sync_all()?;
        if self.corrupt && path.exists() {
            // Preserve the rejected bytes under a unique name; never truncate the only evidence.
            fs::rename(
                path,
                parent.join(format!("drafts-corrupt-{}.json", Uuid::new_v4())),
            )?;
        }
        temporary.persist(path).map_err(|e| e.error)?;
        self.corrupt = false;
        Ok(())
    }
    pub fn get(&self, account: Uuid, scope: Scope) -> String {
        self.accounts
            .iter()
            .find(|a| a.id == account)
            .and_then(|a| a.drafts.iter().find(|d| d.scope == scope))
            .map(|d| d.text.clone())
            .unwrap_or_default()
    }
    pub fn set(&mut self, account: Uuid, scope: Scope, text: &str) {
        self.set_with_uploads(account, scope, text, &[]);
    }
    pub fn uploads(&self, account: Uuid, scope: Scope) -> Vec<Uuid> {
        self.accounts
            .iter()
            .find(|a| a.id == account)
            .and_then(|a| a.drafts.iter().find(|d| d.scope == scope))
            .map(|d| d.uploads.clone())
            .unwrap_or_default()
    }
    pub fn set_with_uploads(&mut self, account: Uuid, scope: Scope, text: &str, uploads: &[Uuid]) {
        let text: String = text.chars().take(4000).collect();
        let mut seen = std::collections::HashSet::new();
        let uploads = uploads
            .iter()
            .copied()
            .filter(|id| seen.insert(*id))
            .take(10)
            .collect::<Vec<_>>();
        let mut current = self
            .accounts
            .iter()
            .position(|a| a.id == account)
            .map(|i| self.accounts.remove(i))
            .unwrap_or(Account {
                id: account,
                drafts: Vec::new(),
            });
        current.drafts.retain(|d| d.scope != scope);
        if !text.is_empty() || !uploads.is_empty() {
            current.drafts.push(Draft {
                scope,
                text,
                uploads,
            });
        }
        if current.drafts.len() > 100 {
            current.drafts.remove(0);
        }
        if !current.drafts.is_empty() {
            self.accounts.push(current);
        }
        if self.accounts.len() > 8 {
            self.accounts.remove(0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn attachment_only_drafts_survive_restart_and_explicit_discard() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let scope = Scope::Conversation(Uuid::new_v4());
        let upload = Uuid::new_v4();
        let mut store = DraftStore::default();
        store.set_with_uploads(a, scope, "", &[upload, upload]);
        store.set_with_uploads(b, scope, "Bob", &[Uuid::new_v4()]);
        store.save(&path).unwrap();
        let mut loaded = DraftStore::load(&path).unwrap();
        assert_eq!(loaded.get(a, scope), "");
        assert_eq!(loaded.uploads(a, scope), vec![upload]);
        assert!(loaded.uploads(a, Scope::Channel(scope.id())).is_empty());
        assert_ne!(loaded.uploads(a, scope), loaded.uploads(b, scope));
        loaded.set_with_uploads(a, scope, "", &[]);
        loaded.save(&path).unwrap();
        let loaded = DraftStore::load(&path).unwrap();
        assert!(loaded.uploads(a, scope).is_empty());
        assert_eq!(loaded.get(b, scope), "Bob");
        assert_eq!(loaded.uploads(b, scope).len(), 1);
    }
    #[test]
    fn old_v1_drafts_load_and_malformed_attachment_lists_preserve_rejected_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        let account = Uuid::new_v4();
        let scope = Scope::Conversation(Uuid::new_v4());
        let mut value = serde_json::json!({"version":1,"accounts":[{"id":account,"drafts":[{"scope":scope,"text":"old client draft"}]}]});
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let legacy = DraftStore::load(&path).unwrap();
        assert_eq!(legacy.get(account, scope), "old client draft");
        assert!(legacy.uploads(account, scope).is_empty());
        for ids in [vec![Uuid::nil(); 2], (0..11).map(Uuid::from_u128).collect()] {
            value["accounts"][0]["drafts"][0]["uploads"] = serde_json::json!(ids);
            let rejected = serde_json::to_vec(&value).unwrap();
            fs::write(&path, &rejected).unwrap();
            let mut store = DraftStore::load(&path).unwrap();
            assert!(store.get(account, scope).is_empty());
            assert!(store.uploads(account, scope).is_empty());
            store.set(account, scope, "recovery");
            store.save(&path).unwrap();
            assert!(
                fs::read_dir(dir.path())
                    .unwrap()
                    .filter_map(Result::ok)
                    .any(|entry| entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with("drafts-corrupt-")
                        && fs::read(entry.path()).unwrap() == rejected)
            );
        }
        let mut bounded = DraftStore::default();
        bounded.set_with_uploads(
            account,
            scope,
            "",
            &(0..20).map(Uuid::from_u128).collect::<Vec<_>>(),
        );
        assert_eq!(bounded.uploads(account, scope).len(), 10);
    }
    #[test]
    fn restart_is_account_and_conversation_scoped_and_discard_is_durable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        let id = Uuid::new_v4();
        let dm = Scope::Conversation(id);
        let channel = Scope::Channel(id);
        let mut store = DraftStore::load(&path).unwrap();
        store.set(a, dm, "private Alice 🦀");
        store.set(b, dm, "private Bob");
        store.set(a, channel, "channel");
        store.save(&path).unwrap();
        let mut restarted = DraftStore::load(&path).unwrap();
        assert_eq!(restarted.get(a, dm), "private Alice 🦀");
        assert_eq!(restarted.get(b, dm), "private Bob");
        assert_eq!(restarted.get(a, channel), "channel");
        assert_eq!(restarted.get(b, channel), "");
        restarted.set(a, dm, "");
        restarted.save(&path).unwrap();
        let restarted = DraftStore::load(&path).unwrap();
        assert_eq!(restarted.get(a, dm), "");
        assert_eq!(restarted.get(b, dm), "private Bob");
    }
    #[test]
    fn bounded_unicode_and_lru_scope_and_account_eviction() {
        let a = Uuid::new_v4();
        let mut store = DraftStore::default();
        let scope = Scope::Conversation(Uuid::new_v4());
        store.set(a, scope, &"🦀".repeat(5000));
        assert_eq!(store.get(a, scope).chars().count(), 4000);
        for _ in 0..100 {
            store.set(a, Scope::Conversation(Uuid::new_v4()), "x");
        }
        assert!(store.get(a, scope).is_empty());
        for _ in 0..8 {
            store.set(Uuid::new_v4(), scope, "new account");
        }
        assert!(store.get(a, scope).is_empty());
    }
    #[test]
    fn corrupt_oversized_unknown_schema_recovers_without_destroying_evidence() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("drafts.json");
        for raw in [
            b"broken".to_vec(),
            br#"{"version":999,"accounts":[]}"#.to_vec(),
            vec![b' '; 24 * 1024 * 1024 + 1],
        ] {
            std::fs::write(&path, &raw).unwrap();
            let mut store = DraftStore::load(&path).unwrap();
            let a = Uuid::new_v4();
            let s = Scope::Conversation(Uuid::new_v4());
            assert_eq!(store.get(a, s), "");
            assert_eq!(std::fs::read(&path).unwrap(), raw);
            store.set(a, s, "recovered");
            store.save(&path).unwrap();
            assert_eq!(DraftStore::load(&path).unwrap().get(a, s), "recovered");
            assert!(std::fs::read_dir(dir.path()).unwrap().any(|e| {
                e.unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("drafts-corrupt-")
            }));
        }
    }
}
