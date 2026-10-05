//! Native parity for existing server/channel APIs. Canonical state follows successful responses.
use super::*;
#[cfg(test)]
#[path = "administration_tests.rs"]
mod administration_tests;
impl Worker {
    pub(super) async fn administration_action(&mut self, action: &str) -> Result<bool, ApiError> {
        if matches!(
            action,
            "Roles" | "roles" | "Members" | "members" | "Manage channels"
        ) {
            self.state.error.clear();
        }
        if matches!(action, "Bans" | "Audit log") {
            self.administration_page(
                if action == "Bans" {
                    "bans"
                } else {
                    "audit-logs"
                },
                "",
                "",
                false,
            )
            .await?;
            return Ok(true);
        }
        if let Some(id) = action
            .strip_prefix("toggle-category:")
            .and_then(|s| s.parse::<Uuid>().ok())
        {
            if self
                .state
                .channels
                .iter()
                .any(|c| c.id == id && c.kind == "category")
                && !self.state.collapsed_categories.remove(&id)
            {
                self.state.collapsed_categories.insert(id);
            }
            return Ok(true);
        }
        if action != "Manage channels" {
            return Ok(false);
        }
        if self.state.capabilities["manage_channels"] != true {
            return Err(ApiError::local(
                "permission",
                "Channel management is unavailable",
            ));
        }
        self.dialog(Dialog{title:"Channels and categories".into(),kind:"channels".into(),description:"Select a channel or category to rename, assign a category, change slowmode, reorder or delete it. Reordering is also available from the keyboard.".into(),rows:self.state.channels.iter().map(|c|serde_json::to_value(c).expect("channel model")).collect(),..Default::default()});
        Ok(true)
    }
    pub(super) async fn administration_row(&mut self, id: Uuid) -> Result<bool, ApiError> {
        match self.dialog.kind.as_str() {
            "audit-logs" => {
                let row = self
                    .dialog
                    .rows
                    .iter()
                    .find(|row| row["id"] == id.to_string())
                    .ok_or_else(ApiError::cancelled)?;
                self.selected_message = Some(id);
                self.dialog(Dialog {
                    title: row["name"].as_str().unwrap_or("Activity details").into(),
                    kind: "audit-entry".into(),
                    description: row["reason"].as_str().unwrap_or_default().into(),
                    field: self.dialog.field.clone(),
                    second: self.dialog.second.clone(),
                    actions: vec!["Back to activity".into()],
                    ..Default::default()
                });
                return Ok(true);
            }
            "audit-actions" => {
                let action = AUDIT_ACTIONS
                    .get(id.as_u128() as usize)
                    .filter(|_| id.as_u128() < AUDIT_ACTIONS.len() as u128)
                    .ok_or_else(|| ApiError::local("audit", "Choose an available activity filter"))?
                    .0;
                let actor = self.dialog.second.clone();
                self.administration_page("audit-logs", action, &actor, false)
                    .await?;
                return Ok(true);
            }
            "audit-actors" => {
                if !id.is_nil() && !self.state.members.iter().any(|u| u.id == id) {
                    return Err(ApiError::local("audit", "Choose an available member"));
                }
                let action = self.dialog.field.clone();
                self.administration_page(
                    "audit-logs",
                    &action,
                    &if id.is_nil() {
                        String::new()
                    } else {
                        id.to_string()
                    },
                    false,
                )
                .await?;
                return Ok(true);
            }
            "member-role-assign" | "member-role-remove" => {
                if !self
                    .dialog
                    .rows
                    .iter()
                    .any(|row| row["id"] == id.to_string())
                {
                    return Err(ApiError::local("role", "Choose an available role"));
                }
                let assigning = self.dialog.kind == "member-role-assign";
                let member = self.selected_message.ok_or_else(ApiError::cancelled)?;
                // Revalidate the named picker against canonical roles/membership.
                let choices = self.member_role_choices(assigning).await?;
                if !choices.iter().any(|row| row["id"] == id.to_string()) {
                    return Err(ApiError::local("role", "This role is no longer available"));
                }
                let server = self.state.server.ok_or_else(ApiError::cancelled)?;
                let _: Value = self
                    .api
                    .mutate(
                        if assigning {
                            reqwest::Method::PUT
                        } else {
                            reqwest::Method::DELETE
                        },
                        &format!("servers/{server}/members/{member}/roles/{id}"),
                        None,
                    )
                    .await?;
                self.bootstrap().await?;
                self.dialog = Dialog::default();
                (self.notify)(Update::CloseDialog);
                return Ok(true);
            }
            _ => {}
        }
        if self.dialog.kind != "channels" {
            return Ok(false);
        }
        if self.state.capabilities["manage_channels"] != true {
            return Err(ApiError::local(
                "permission",
                "Channel management is unavailable",
            ));
        }
        let Some(channel) = self.state.channels.iter().find(|c| c.id == id) else {
            return Ok(true);
        };
        let mut actions = vec![
            "Save channel".into(),
            "Move up".into(),
            "Move down".into(),
            "Delete channel".into(),
        ];
        if channel.kind != "category" {
            actions.push("Choose category".into());
        }
        if channel.kind == "text" {
            actions.push("Slowmode settings".into());
        }
        self.selected_message = Some(id);
        self.dialog(Dialog {
            title: format!("Edit {} {}", channel.kind, channel.name),
            kind: "edit-channel".into(),
            field_label: "Name".into(),
            field: channel.name.clone(),
            second_label: String::new(),
            actions,
            ..Default::default()
        });
        Ok(true)
    }
    pub(super) async fn administration_dialog(
        &mut self,
        action: &str,
        field: &str,
        second: &str,
    ) -> Result<bool, ApiError> {
        let kind = self.dialog.kind.clone();
        if kind == "audit-entry" && action == "Back to activity" {
            let filters = (self.dialog.field.clone(), self.dialog.second.clone());
            self.administration_page("audit-logs", &filters.0, &filters.1, false)
                .await?;
            return Ok(true);
        }
        if matches!(kind.as_str(), "bans" | "audit-logs") {
            match action {
                "Search bans" | "Retry bans" if kind == "bans" => {
                    self.administration_page("bans", field.trim(), "", false)
                        .await?
                }
                "Load more bans" if kind == "bans" => {
                    let search = self.dialog.field.clone();
                    self.administration_page("bans", &search, "", true).await?;
                }
                "More audit entries" if kind == "audit-logs" => {
                    let filters = (self.dialog.field.clone(), self.dialog.second.clone());
                    self.administration_page("audit-logs", &filters.0, &filters.1, true)
                        .await?;
                }
                "Retry activity" if kind == "audit-logs" => {
                    let filters = (self.dialog.field.clone(), self.dialog.second.clone());
                    self.administration_page("audit-logs", &filters.0, &filters.1, false)
                        .await?;
                }
                "Apply audit filters" if kind == "audit-logs" => {
                    self.administration_page("audit-logs", field, second, false)
                        .await?
                }
                "Clear filters" if kind == "audit-logs" => {
                    self.administration_page("audit-logs", "", "", false)
                        .await?
                }
                "Choose action" if kind == "audit-logs" => {
                    self.dialog(Dialog { title:"Filter activity".into(), kind:"audit-actions".into(), field:self.dialog.field.clone(), second:self.dialog.second.clone(),
                        rows:AUDIT_ACTIONS.iter().enumerate().map(|(index, (_,name))|json!({"id":Uuid::from_u128(index as u128),"name":name})).collect(), ..Default::default() });
                }
                "Choose actor" if kind == "audit-logs" => {
                    let mut rows = vec![json!({"id":Uuid::nil(),"name":"Everyone"})];
                    rows.extend(self.state.members.iter().map(|user|json!({"id":user.id,"name":user.display_name,"reason":format!("@{}",user.username)})));
                    self.dialog(Dialog {
                        title: "Filter actor".into(),
                        kind: "audit-actors".into(),
                        field: self.dialog.field.clone(),
                        second: self.dialog.second.clone(),
                        rows,
                        ..Default::default()
                    });
                }
                _ => return Ok(false),
            }
            return Ok(true);
        }
        if kind == "member-command" && matches!(action, "Assign role" | "Remove role") {
            let assigning = action == "Assign role";
            let rows = self.member_role_choices(assigning).await?;
            self.dialog(Dialog {
                title: if assigning {
                    "Choose a role to assign"
                } else {
                    "Choose a role to remove"
                }
                .into(),
                kind: if assigning {
                    "member-role-assign"
                } else {
                    "member-role-remove"
                }
                .into(),
                description: if rows.is_empty() {
                    "No available roles for this member."
                } else {
                    "Select a named role. Managed and higher roles are unavailable."
                }
                .into(),
                rows,
                ..Default::default()
            });
            return Ok(true);
        }
        if !matches!(
            self.dialog.kind.as_str(),
            "edit-channel" | "channel-slowmode"
        ) {
            return Ok(false);
        }
        let id = self.selected_message.ok_or_else(ApiError::cancelled)?;
        let channel = self
            .state
            .channels
            .iter()
            .find(|c| c.id == id)
            .cloned()
            .ok_or_else(ApiError::cancelled)?;
        if action == "Choose category" {
            let mut rows = vec![json!({"id":Uuid::nil(),"name":"No category"})];
            rows.extend(
                self.state
                    .channels
                    .iter()
                    .filter(|c| c.kind == "category")
                    .map(|c| serde_json::to_value(c).expect("channel")),
            );
            self.dialog(Dialog {
                title: format!("Category for {}", channel.name),
                kind: "channel-category".into(),
                rows,
                ..Default::default()
            });
            return Ok(true);
        }
        if action == "Slowmode settings" {
            self.dialog(Dialog {
                title: format!("Slowmode for {}", channel.name),
                kind: "channel-slowmode".into(),
                field_label: "Seconds between messages (0 disables)".into(),
                field: channel.slowmode_seconds.to_string(),
                second_label: "Reason (moderators only)".into(),
                actions: vec!["Save slowmode".into()],
                ..Default::default()
            });
            return Ok(true);
        }
        let body = match action {
            "Save slowmode" => {
                let seconds = field
                    .parse::<u64>()
                    .ok()
                    .filter(|s| *s <= 21600)
                    .ok_or_else(|| ApiError::local("slowmode", "Use 0–21600 seconds"))?;
                json!({"slowmode_seconds":seconds,"reason":second})
            }
            "Save channel" => json!({"name":field}),
            "Move up" | "Move down" => {
                let mut siblings = self
                    .state
                    .channels
                    .iter()
                    .filter(|c| {
                        c.category_id == channel.category_id
                            && (c.kind == "category") == (channel.kind == "category")
                    })
                    .collect::<Vec<_>>();
                siblings.sort_by_key(|c| c.position);
                let index = siblings
                    .iter()
                    .position(|c| c.id == id)
                    .ok_or_else(ApiError::cancelled)?;
                let target = if action == "Move up" {
                    index.checked_sub(1)
                } else {
                    (index + 1 < siblings.len()).then_some(index + 1)
                };
                let Some(target) = target else {
                    return Ok(true);
                };
                json!({"position":siblings[target].position})
            }
            "Delete channel" => {
                let _: Value = self
                    .api
                    .mutate(reqwest::Method::DELETE, &format!("channels/{id}"), None)
                    .await?;
                if self.state.scope == Some(Scope::Channel(id)) {
                    self.save_draft();
                    self.state.scope = None;
                    self.state.messages.clear();
                    self.state.draft.clear();
                }
                self.bootstrap().await?;
                (self.notify)(Update::CloseDialog);
                return Ok(true);
            }
            _ => return Ok(false),
        };
        let _: Channel = self
            .api
            .mutate(
                reqwest::Method::PATCH,
                &format!("channels/{id}"),
                Some(body),
            )
            .await?;
        self.bootstrap().await?;
        (self.notify)(Update::CloseDialog);
        Ok(true)
    }
}

const AUDIT_ACTIONS: &[(&str, &str)] = &[
    ("", "All activity"),
    ("member.kicked", "Kicks"),
    ("member.banned", "Bans"),
    ("member.unbanned", "Unbans"),
    ("member.timed_out", "Timeouts"),
    ("member.timeout_removed", "Timeout removals"),
    ("message.moderator_deleted", "Message removals"),
    ("channel.created", "New channels"),
    ("channel.updated", "Channel changes"),
    ("channel.deleted", "Deleted channels"),
    ("role.created", "New roles"),
    ("role.updated", "Role changes"),
    ("role.deleted", "Deleted roles"),
    ("role.assigned", "Role assignments"),
    ("role.unassigned", "Role removals"),
    ("invite.created", "New invitations"),
    ("invite.revoked", "Revoked invitations"),
    ("server.updated", "Server changes"),
];
fn audit_row(row: Value) -> Value {
    let mut safe = serde_json::Map::new();
    for key in [
        "id",
        "server_id",
        "actor_id",
        "actor_username",
        "action",
        "target_type",
        "target_id",
        "occurred_at",
    ] {
        if let Some(value) = row.get(key) {
            safe.insert(key.into(), value.clone());
        }
    }
    let mut metadata = serde_json::Map::new();
    let source = &row["metadata_safe"];
    if let Some(reason) = source["reason"].as_str() {
        metadata.insert("reason".into(), json!(reason));
    }
    for key in ["slowmode_seconds", "previous_slowmode_seconds"] {
        if let Some(value) = source[key].as_u64() {
            metadata.insert(key.into(), json!(value));
        }
    }
    if let Some(value) = source["duration_seconds"]
        .as_str()
        .filter(|s| s.len() <= 20 && s.parse::<u64>().is_ok())
    {
        metadata.insert("duration_seconds".into(), json!(value));
    }
    let mut details = vec![format!(
        "{} · {}",
        row["actor_username"]
            .as_str()
            .map(|s| format!("@{s}"))
            .unwrap_or_else(|| "Unavailable actor".into()),
        row["occurred_at"].as_str().unwrap_or_default()
    )];
    if let Some(reason) = metadata.get("reason").and_then(Value::as_str) {
        details.push(reason.into());
    }
    if let Some(seconds) = metadata.get("slowmode_seconds").and_then(Value::as_u64) {
        let before = metadata
            .get("previous_slowmode_seconds")
            .and_then(Value::as_u64)
            .map(|s| format!("{s} → "))
            .unwrap_or_default();
        details.push(format!("Slowmode {before}{seconds} seconds"));
    }
    if let Some(seconds) = metadata.get("duration_seconds").and_then(Value::as_str) {
        details.push(format!("Timeout: {seconds} seconds"));
    }
    if let Some(target) = row["target_id"].as_str() {
        details.push(format!(
            "{}: {target}",
            row["target_type"]
                .as_str()
                .unwrap_or("Target")
                .replace('_', " ")
        ));
    }
    safe.insert("metadata_safe".into(), Value::Object(metadata));
    safe.insert(
        "name".into(),
        json!(
            row["action"]
                .as_str()
                .unwrap_or("Activity")
                .replace(['.', '_'], " ")
        ),
    );
    safe.insert("reason".into(), json!(details.join(" · ")));
    Value::Object(safe)
}

impl Worker {
    fn administration_path(
        &self,
        kind: &str,
        field: &str,
        second: &str,
        cursor: Option<&str>,
    ) -> Result<String, ApiError> {
        let server = self
            .state
            .server
            .ok_or_else(|| ApiError::local("server", "Select a server"))?;
        if kind == "bans" && field.chars().count() > 64 {
            return Err(ApiError::local(
                "search",
                "Use up to 64 characters to search bans",
            ));
        }
        if kind == "audit-logs"
            && (!AUDIT_ACTIONS.iter().any(|(action, _)| *action == field)
                || (!second.is_empty() && second.parse::<Uuid>().is_err()))
        {
            return Err(ApiError::local(
                "audit",
                "Choose valid activity and actor filters",
            ));
        }
        let mut query = url::form_urlencoded::Serializer::new(String::new());
        query.append_pair("limit", "50");
        if !field.is_empty() {
            query.append_pair(if kind == "bans" { "search" } else { "action" }, field);
        }
        if kind == "audit-logs" && !second.is_empty() {
            query.append_pair("actor_id", second);
        }
        if let Some(cursor) = cursor {
            query.append_pair("cursor", cursor);
        }
        Ok(format!("servers/{server}/{kind}?{}", query.finish()))
    }
    fn administration_description(
        &self,
        kind: &str,
        field: &str,
        second: &str,
        empty: bool,
    ) -> String {
        let mut description = if kind == "bans" {
            "Select a banned member to review and confirm an unban.".to_owned()
        } else {
            let action = AUDIT_ACTIONS
                .iter()
                .find(|(key, _)| *key == field)
                .map(|(_, name)| *name)
                .unwrap_or("All activity");
            let actor = self
                .state
                .members
                .iter()
                .find(|u| u.id.to_string() == second)
                .map(|u| u.display_name.as_str())
                .unwrap_or("Everyone");
            format!(
                "Activity: {action}. Actor: {actor}. Only approved moderation details are shown."
            )
        };
        if empty {
            description.push_str(if kind == "bans" {
                " No active bans found."
            } else {
                " No activity found."
            });
        }
        description
    }
    async fn administration_records(
        &self,
        kind: &str,
        field: &str,
        second: &str,
        pages: usize,
    ) -> Result<Page<Value>, ApiError> {
        let mut rows = Vec::<Value>::new();
        let mut cursor: Option<String> = None;
        for _ in 0..pages.clamp(1, 11) {
            let path = self.administration_path(kind, field, second, cursor.as_deref())?;
            let page: Page<Value> = self.api.get(&path).await?;
            for row in page.items {
                let row = if kind == "audit-logs" {
                    audit_row(row)
                } else {
                    row
                };
                if rows.len() < 512 && !rows.iter().any(|old| old["id"] == row["id"]) {
                    rows.push(row);
                }
            }
            let previous = cursor;
            cursor = page.next_cursor;
            if rows.len() == 512 {
                cursor = None;
            }
            if cursor.is_none() || cursor == previous {
                break;
            }
        }
        Ok(Page {
            items: rows,
            next_cursor: cursor,
        })
    }
    async fn administration_page(
        &mut self,
        kind: &str,
        field: &str,
        second: &str,
        more: bool,
    ) -> Result<(), ApiError> {
        let cursor = if more {
            self.dialog.next_cursor.clone()
        } else {
            None
        };
        if more && (cursor.is_none() || self.dialog.rows.len() >= 512) {
            return Ok(());
        }
        let path = self.administration_path(kind, field, second, cursor.as_deref())?;
        let mut view = if more {
            self.dialog.clone()
        } else {
            Dialog {
                title: if kind == "bans" {
                    "Server bans"
                } else {
                    "Server audit log"
                }
                .into(),
                kind: kind.into(),
                field_label: if kind == "bans" { "Search bans" } else { "" }.into(),
                field: field.into(),
                second: second.into(),
                ..Default::default()
            }
        };
        view.read_only = false;
        view.preserve_fields = more;
        view.actions = self.administration_page_actions(kind, view.next_cursor.is_some());
        view.description = self.administration_description(kind, field, second, false);
        self.state.error.clear();
        self.dialog(view);
        let page: Page<Value> = self.api.get(&path).await?;
        if !more {
            self.dialog.rows.clear();
        }
        for row in page.items {
            let row = if kind == "audit-logs" {
                audit_row(row)
            } else {
                row
            };
            if !self.dialog.rows.iter().any(|old| old["id"] == row["id"])
                && self.dialog.rows.len() < 512
            {
                self.dialog.rows.push(row);
            }
        }
        self.dialog.next_cursor = if self.dialog.rows.len() < 512 {
            page.next_cursor
        } else {
            None
        };
        self.dialog.actions =
            self.administration_page_actions(kind, self.dialog.next_cursor.is_some());
        self.dialog.description =
            self.administration_description(kind, field, second, self.dialog.rows.is_empty());
        let mut completed = self.dialog.clone();
        completed.preserve_fields = true;
        (self.notify)(Update::Dialog(completed));
        Ok(())
    }
    fn administration_page_actions(&self, kind: &str, more: bool) -> Vec<String> {
        let mut actions = if kind == "bans" {
            vec!["Search bans".into(), "Retry bans".into()]
        } else {
            vec![
                "Choose action".into(),
                "Choose actor".into(),
                "Clear filters".into(),
                "Retry activity".into(),
            ]
        };
        if more {
            actions.push(
                if kind == "bans" {
                    "Load more bans"
                } else {
                    "More audit entries"
                }
                .into(),
            );
        }
        actions
    }
    pub(super) fn role_read_only(&self, role: &Value, roles: &[Value]) -> bool {
        let owner = self
            .state
            .servers
            .iter()
            .find(|s| Some(s.id) == self.state.server)
            .is_some_and(|s| Some(s.owner_id) == self.state.user.as_ref().map(|u| u.id));
        let assigned = self
            .state
            .user
            .as_ref()
            .and_then(|u| self.state.member_roles.get(&u.id));
        let highest = roles
            .iter()
            .filter(|r| {
                assigned.is_some_and(|ids| {
                    r["id"]
                        .as_str()
                        .and_then(|s| s.parse::<Uuid>().ok())
                        .is_some_and(|id| ids.contains(&id))
                })
            })
            .filter_map(|r| r["position"].as_i64())
            .max()
            .unwrap_or(0);
        role.is_null()
            || role["managed"] == true
            || self.state.capabilities["manage_roles"] != true
            || (!owner && role["position"].as_i64().unwrap_or(0) >= highest)
    }
    async fn member_role_choices(&self, assigning: bool) -> Result<Vec<Value>, ApiError> {
        if self.state.capabilities["manage_roles"] != true {
            return Err(ApiError::local(
                "permission",
                "Role assignment is unavailable",
            ));
        }
        let server = self.state.server.ok_or_else(ApiError::cancelled)?;
        let target = self.selected_message.ok_or_else(ApiError::cancelled)?;
        let roles_path = format!("servers/{server}/roles");
        let members_path = format!("servers/{server}/members");
        let (roles, members): (Page<Value>, Page<Value>) =
            tokio::try_join!(self.api.get(&roles_path), self.api.get(&members_path))?;
        let member = members
            .items
            .iter()
            .find(|row| row["id"] == target.to_string())
            .ok_or_else(ApiError::cancelled)?;
        let assigned =
            serde_json::from_value::<Vec<Uuid>>(member["role_ids"].clone()).unwrap_or_default();
        Ok(roles
            .items
            .iter()
            .filter(|role| !self.role_read_only(role, &roles.items))
            .filter(|role| {
                role["id"]
                    .as_str()
                    .and_then(|s| s.parse::<Uuid>().ok())
                    .is_some_and(|id| assigned.contains(&id) != assigning)
            })
            .cloned()
            .collect())
    }
    pub(super) async fn administration_refresh(&mut self) -> Result<(), ApiError> {
        let Some(server) = self.state.server else {
            return Ok(());
        };
        match self.dialog.kind.as_str() {
            "roles" => {
                let roles: Page<Value> = self.api.get(&format!("servers/{server}/roles")).await?;
                self.dialog.rows = roles.items;
                self.dialog.actions = if self.state.capabilities["manage_roles"] == true {
                    vec!["Create role".into()]
                } else {
                    Vec::new()
                };
            }
            "edit-role" | "create-role" => {
                let roles: Page<Value> = self.api.get(&format!("servers/{server}/roles")).await?;
                let row = roles
                    .items
                    .iter()
                    .find(|r| {
                        r["id"].as_str().and_then(|s| s.parse::<Uuid>().ok())
                            == self.selected_message
                    })
                    .unwrap_or(&Value::Null);
                self.dialog.read_only = if self.dialog.kind == "create-role" {
                    self.state.capabilities["manage_roles"] != true
                } else {
                    self.role_read_only(row, &roles.items)
                };
                if self.dialog.read_only {
                    self.dialog.actions.clear();
                    self.dialog.description="This role is no longer editable with your current permissions. Your unsaved values are preserved.".into();
                } else {
                    self.dialog.description="Administrator grants all permissions and bypasses ordinary restrictions. Choose permissions below. Changes apply after you save.".into();
                    let mask = self.dialog.second.parse::<u64>().unwrap_or_default();
                    self.dialog.actions = vec!["Save role".into()];
                    if self.dialog.kind == "edit-role" {
                        self.dialog.actions.push("Delete role".into());
                    }
                    self.dialog
                        .actions
                        .extend(crate::permissions::actions(mask));
                }
            }
            "channels" => {
                self.dialog.rows = self
                    .state
                    .channels
                    .iter()
                    .map(|c| serde_json::to_value(c).expect("channel"))
                    .collect();
                self.dialog.read_only = self.state.capabilities["manage_channels"] != true;
            }
            "edit-channel" | "channel-slowmode" | "channel-category" => {
                self.dialog.read_only = self.state.capabilities["manage_channels"] != true
                    || !self
                        .state
                        .channels
                        .iter()
                        .any(|c| Some(c.id) == self.selected_message);
                if self.dialog.read_only {
                    self.dialog.actions.clear();
                    self.dialog.description =
                        "This channel is no longer editable. Your unsaved values are preserved."
                            .into();
                }
            }
            "member-role-assign" | "member-role-remove" => {
                if self.state.capabilities["manage_roles"] != true {
                    self.dialog.rows.clear();
                    self.dialog.read_only = true;
                    self.dialog.description = "Role assignment is no longer available.".into();
                } else {
                    self.dialog.rows = self
                        .member_role_choices(self.dialog.kind == "member-role-assign")
                        .await?;
                }
            }
            "bans" | "ban-command" | "audit-logs" | "audit-entry" => {
                let key = if matches!(self.dialog.kind.as_str(), "bans" | "ban-command") {
                    "ban_members"
                } else {
                    "view_audit_log"
                };
                if self.state.capabilities[key] != true {
                    self.dialog.rows.clear();
                    self.dialog.next_cursor = None;
                    self.dialog.read_only = true;
                    self.dialog.actions.clear();
                    self.dialog.description =
                        "Access to these moderation records is no longer available.".into();
                } else {
                    let kind = self.dialog.kind.clone();
                    let field = self.dialog.field.clone();
                    let actor = if matches!(kind.as_str(), "audit-logs" | "audit-entry") {
                        self.dialog.second.clone()
                    } else {
                        String::new()
                    };
                    let endpoint = if matches!(kind.as_str(), "bans" | "ban-command") {
                        "bans"
                    } else {
                        "audit-logs"
                    };
                    let pages = if matches!(kind.as_str(), "ban-command" | "audit-entry") {
                        11
                    } else {
                        self.dialog.rows.len().max(1).div_ceil(50)
                    };
                    let page = self
                        .administration_records(endpoint, &field, &actor, pages)
                        .await?;
                    if matches!(kind.as_str(), "bans" | "audit-logs") {
                        self.dialog.rows = page.items;
                        self.dialog.next_cursor = page.next_cursor;
                        self.dialog.read_only = false;
                        self.dialog.actions = self.administration_page_actions(
                            endpoint,
                            self.dialog.next_cursor.is_some(),
                        );
                        self.dialog.description = self.administration_description(
                            endpoint,
                            &field,
                            &actor,
                            self.dialog.rows.is_empty(),
                        );
                    } else if kind == "ban-command" {
                        let row = page.items.iter().find(|row| {
                            row["user"]["id"]
                                .as_str()
                                .or_else(|| row["user_id"].as_str())
                                .and_then(|s| s.parse::<Uuid>().ok())
                                == self.selected_message
                        });
                        self.dialog.read_only = row.is_none();
                        self.dialog.actions = if row.is_some() {
                            vec!["Unban".into()]
                        } else {
                            Vec::new()
                        };
                        self.dialog.description=row.map(|row|row["reason"].as_str().unwrap_or("No reason supplied").to_owned()).unwrap_or_else(||"This ban is no longer available in the current search. Your unsaved reason is preserved.".into());
                    } else {
                        let row = page.items.iter().find(|row| {
                            row["id"].as_str().and_then(|s| s.parse::<Uuid>().ok())
                                == self.selected_message
                        });
                        self.dialog.read_only = false;
                        self.dialog.description=row.map(|row|row["reason"].as_str().unwrap_or_default().to_owned()).unwrap_or_else(||"This activity is outside the current record window. Return to the filtered list to review recent activity.".into());
                        self.dialog.actions = vec!["Back to activity".into()];
                    }
                }
            }
            _ => return Ok(()),
        }
        let mut view = self.dialog.clone();
        view.preserve_fields = true;
        (self.notify)(Update::Dialog(view));
        Ok(())
    }
}
