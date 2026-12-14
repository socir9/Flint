use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize, Default)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub display_name: String,
    pub avatar_storage_id: Option<Uuid>,
    #[serde(default, deserialize_with = "null_string")]
    pub bio: String,
    #[serde(default)]
    pub status_text: Option<String>,
    #[serde(default)]
    pub banner_storage_id: Option<Uuid>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub pill_secondary_color: Option<String>,
    #[serde(default)]
    pub pill_style: Option<i32>,
}
impl User {
    pub fn initials(&self) -> String {
        initials(&self.display_name)
    }
}
fn null_string<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}
pub fn initials(value: &str) -> String {
    let result: String = value
        .split_whitespace()
        .take(2)
        .filter_map(|part| part.chars().next())
        .flat_map(char::to_uppercase)
        .collect();
    if result.is_empty() {
        "OC".into()
    } else {
        result
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Conversation {
    pub id: Uuid,
    pub participants: Vec<User>,
    pub last_activity_at: DateTime<Utc>,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Server {
    pub id: Uuid,
    pub name: String,
    pub owner_id: Uuid,
    #[serde(default)]
    pub description: Option<String>,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Channel {
    pub id: Uuid,
    pub server_id: Uuid,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub category_id: Option<Uuid>,
    pub position: i64,
    #[serde(default)]
    pub slowmode_seconds: u64,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Attachment {
    pub id: Uuid,
    pub upload_id: Uuid,
    pub filename: String,
    pub content_type: String,
    pub size: u64,
    #[serde(default)]
    pub scan_status: String,
    #[serde(default)]
    pub voice: Option<Value>,
}
#[derive(Clone, Deserialize, Serialize)]
pub struct Message {
    pub id: Uuid,
    pub author_id: Option<Uuid>,
    pub direct_conversation_id: Option<Uuid>,
    pub channel_id: Option<Uuid>,
    pub content: Option<String>,
    pub reply_to_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    #[serde(alias = "edited_at")]
    pub updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub is_pinned: bool,
    #[serde(default)]
    pub client_nonce: Option<Uuid>,
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    #[serde(default)]
    pub reactions: Vec<Value>,
    #[serde(default)]
    pub reactions_revision: u64,
    #[serde(default)]
    pub reply: Option<Value>,
    #[serde(default)]
    pub is_deleted: bool,
    #[serde(default)]
    pub deleted_at: Option<DateTime<Utc>>,
}
#[derive(Clone, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    #[serde(default)]
    pub next_cursor: Option<String>,
}
#[derive(Clone, Deserialize)]
pub struct DirectCall {
    pub conversation_id: Uuid,
    pub call_id: Uuid,
    pub caller_id: Uuid,
    pub state: String,
    pub expires_at: DateTime<Utc>,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scope {
    Conversation(Uuid),
    Channel(Uuid),
}
impl Scope {
    pub fn id(self) -> Uuid {
        match self {
            Self::Conversation(id) | Self::Channel(id) => id,
        }
    }
    pub fn path(self) -> String {
        match self {
            Self::Conversation(id) => format!("direct-conversations/{id}"),
            Self::Channel(id) => format!("channels/{id}"),
        }
    }
    pub fn target(self) -> Value {
        match self {
            Self::Conversation(id) => serde_json::json!({"conversation_id":id}),
            Self::Channel(id) => serde_json::json!({"channel_id":id}),
        }
    }
}

#[derive(Clone, Deserialize)]
pub struct PreparedUpload {
    pub id: Uuid,
    pub upload_url: String,
    pub upload_method: String,
    pub upload_fields: std::collections::HashMap<String, String>,
}
#[derive(Clone, Deserialize)]
pub struct Upload {
    pub id: Uuid,
    pub state: String,
    pub filename: String,
    pub detected_content_type: Option<String>,
    pub actual_size: Option<u64>,
    pub checksum_sha256: Option<String>,
    pub voice: Option<Value>,
    #[serde(default)]
    pub scan_status: String,
}
#[derive(Deserialize)]
pub struct MediaToken {
    pub server_url: String,
    pub participant_token: String,
    pub room_name: String,
    pub resource_id: Uuid,
    pub resource_type: String,
    pub publish_sources: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_names_are_not_sliced_as_bytes() {
        assert_eq!(initials("Łucja Żak"), "ŁŻ");
        assert_eq!(initials(""), "OC");
    }
    #[test]
    fn typed_scope_keeps_conversation_and_channel_endpoints_distinct() {
        let id = Uuid::new_v4();
        assert!(Scope::Channel(id).path().starts_with("channels/"));
        assert!(
            Scope::Conversation(id)
                .target()
                .get("conversation_id")
                .is_some()
        );
    }
}
