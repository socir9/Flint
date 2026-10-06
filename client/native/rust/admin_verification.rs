//! Owned-backend acceptance of the exact native application command handlers.
use super::*;
pub async fn verify_admin(
    first: &ApiClient,
    second: &ApiClient,
    alice: &User,
    bob: &User,
    server: &Server,
    channel: &Channel,
) -> Result<(), ApiError> {
    let invite: Value = first
        .mutate(
            reqwest::Method::POST,
            &format!("servers/{}/invites", server.id),
            Some(json!({})),
        )
        .await?;
    let code = invite["code"]
        .as_str()
        .ok_or_else(|| ApiError::local("fixture", "Invite code missing"))?;
    let _: Value = second
        .mutate(reqwest::Method::POST, &format!("invites/{code}/join"), None)
        .await?;
    let mut owner = Worker::new(Arc::new(first.clone()), Arc::new(|_| {}));
    let mut member = Worker::new(Arc::new(second.clone()), Arc::new(|_| {}));
    owner.state.user = Some(alice.clone());
    owner.state.epoch = first.epoch();
    member.state.user = Some(bob.clone());
    member.state.epoch = second.epoch();
    owner.bootstrap().await?;
    member.bootstrap().await?;
    let (events, _receiver) = mpsc::channel(128);
    owner
        .command(Command::SelectServer(Some(server.id)), events.clone())
        .await?;
    member
        .command(Command::SelectServer(Some(server.id)), events.clone())
        .await?;
    owner
        .command(Command::Action("Members".into()), events.clone())
        .await?;
    let row = owner
        .dialog
        .rows
        .iter()
        .find(|r| r["user"]["id"] == bob.id.to_string())
        .ok_or_else(|| ApiError::local("fixture", "Native member row missing"))?;
    let id = row["id"]
        .as_str()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| ApiError::local("fixture", "Native member id missing"))?;
    owner
        .command(Command::DialogRow(id), events.clone())
        .await?;
    owner
        .command(
            Command::DialogAction {
                action: "Timeout 10 minutes".into(),
                field: String::new(),
                second: "Synthetic cool down".into(),
            },
            events.clone(),
        )
        .await?;
    let caps: Value = second
        .get(&format!("servers/{}/capabilities", server.id))
        .await?;
    if caps["timeout_until"].is_null() {
        return Err(ApiError::local(
            "acceptance",
            "Native timeout handler did not affect member",
        ));
    }
    owner
        .command(
            Command::DialogAction {
                action: "Clear timeout".into(),
                field: String::new(),
                second: "Synthetic review complete".into(),
            },
            events.clone(),
        )
        .await?;
    let caps: Value = second
        .get(&format!("servers/{}/capabilities", server.id))
        .await?;
    if !caps["timeout_until"].is_null() {
        return Err(ApiError::local("acceptance", "Timeout was not cleared"));
    }
    owner
        .command(Command::Action("Manage channels".into()), events.clone())
        .await?;
    if owner.dialog.kind != "channels" {
        return Err(ApiError::local(
            "acceptance",
            "Native channel/category administration is missing",
        ));
    }
    owner
        .command(Command::DialogRow(channel.id), events.clone())
        .await?;
    if owner.dialog.kind != "edit-channel" {
        return Err(ApiError::local(
            "acceptance",
            "Native channel editor is missing",
        ));
    }
    owner
        .command(
            Command::DialogAction {
                action: "Slowmode settings".into(),
                field: String::new(),
                second: String::new(),
            },
            events.clone(),
        )
        .await?;
    owner
        .command(
            Command::DialogAction {
                action: "Save slowmode".into(),
                field: "30".into(),
                second: "Synthetic burst review".into(),
            },
            events.clone(),
        )
        .await?;
    let updated: Channel = first.get(&format!("channels/{}", channel.id)).await?;
    if updated.slowmode_seconds != 30 {
        return Err(ApiError::local(
            "acceptance",
            "Native slowmode mutation did not reach backend",
        ));
    }
    let _: Message = second
        .send_message(
            Scope::Channel(channel.id),
            &format!("Hello @{}", alice.username),
            Uuid::new_v4(),
            None,
            &[],
        )
        .await?;
    let mut restarted = Worker::new(Arc::new(first.clone()), Arc::new(|_| {}));
    restarted.state.user = Some(alice.clone());
    restarted.state.epoch = first.epoch();
    restarted.bootstrap().await?;
    if restarted.state.server.is_some()
        || restarted
            .state
            .unread
            .get(&Scope::Channel(channel.id))
            .copied()
            .unwrap_or_default()
            == 0
    {
        return Err(ApiError::local(
            "acceptance",
            "Inactive community unread was not restored before server selection",
        ));
    }
    restarted
        .command(Command::SelectServer(Some(server.id)), events.clone())
        .await?;
    if restarted
        .state
        .unread
        .get(&Scope::Channel(channel.id))
        .copied()
        .unwrap_or_default()
        == 0
    {
        return Err(ApiError::local(
            "acceptance",
            "Native unread state is not restored after restart",
        ));
    }

    // Every operation below uses the same command handlers as the Slint UI.
    owner
        .command(Command::Action("Create category".into()), events.clone())
        .await?;
    edit(&mut owner, &events, "Create", "Operations", "").await?;
    let category = owner
        .state
        .channels
        .iter()
        .find(|c| c.name == "Operations")
        .ok_or_else(|| ApiError::local("acceptance", "Native category creation missing"))?
        .id;
    owner
        .command(Command::Action("Manage channels".into()), events.clone())
        .await?;
    owner
        .command(Command::DialogRow(channel.id), events.clone())
        .await?;
    edit(&mut owner, &events, "Choose category", "", "").await?;
    owner
        .command(Command::DialogRow(category), events.clone())
        .await?;
    if owner
        .state
        .channels
        .iter()
        .find(|c| c.id == channel.id)
        .and_then(|c| c.category_id)
        != Some(category)
    {
        return Err(ApiError::local(
            "acceptance",
            "Native category picker did not assign channel",
        ));
    }
    owner
        .command(
            Command::Action(format!("toggle-category:{category}")),
            events.clone(),
        )
        .await?;
    if !owner.state.collapsed_categories.contains(&category) {
        return Err(ApiError::local(
            "acceptance",
            "Native category collapse missing",
        ));
    }
    owner
        .command(
            Command::Action(format!("toggle-category:{category}")),
            events.clone(),
        )
        .await?;
    owner
        .command(Command::Action("Manage channels".into()), events.clone())
        .await?;
    owner
        .command(Command::DialogRow(category), events.clone())
        .await?;
    edit(
        &mut owner,
        &events,
        "Save channel",
        "Renamed operations",
        "",
    )
    .await?;
    owner
        .command(
            Command::Action("Create text channel".into()),
            events.clone(),
        )
        .await?;
    edit(&mut owner, &events, "Create", "second-native", "").await?;
    let other = owner
        .state
        .channels
        .iter()
        .find(|c| c.name == "second-native")
        .ok_or_else(|| ApiError::local("acceptance", "Second native channel missing"))?
        .id;
    owner
        .command(Command::Action("Manage channels".into()), events.clone())
        .await?;
    owner
        .command(Command::DialogRow(other), events.clone())
        .await?;
    edit(&mut owner, &events, "Choose category", "", "").await?;
    owner
        .command(Command::DialogRow(category), events.clone())
        .await?;
    owner
        .command(Command::Action("Manage channels".into()), events.clone())
        .await?;
    owner
        .command(Command::DialogRow(other), events.clone())
        .await?;
    edit(&mut owner, &events, "Move up", "", "").await?;
    let first_pos = owner
        .state
        .channels
        .iter()
        .find(|c| c.id == other)
        .unwrap()
        .position;
    let second_pos = owner
        .state
        .channels
        .iter()
        .find(|c| c.id == channel.id)
        .unwrap()
        .position;
    if first_pos >= second_pos {
        return Err(ApiError::local(
            "acceptance",
            "Native canonical channel order did not change",
        ));
    }
    owner
        .command(Command::Action("Manage channels".into()), events.clone())
        .await?;
    owner
        .command(Command::DialogRow(category), events.clone())
        .await?;
    edit(&mut owner, &events, "Delete channel", "", "").await?;
    if owner.state.channels.iter().any(|c| c.id == category)
        || !owner
            .state
            .channels
            .iter()
            .any(|c| c.id == channel.id && c.category_id.is_none())
    {
        return Err(ApiError::local(
            "acceptance",
            "Deleting native category deleted child or retained its parent",
        ));
    }
    owner
        .command(Command::Action("Roles".into()), events.clone())
        .await?;
    edit(&mut owner, &events, "Create role", "", "").await?;
    let bit = crate::permissions::registry()
        .iter()
        .find(|p| p.key == "SEND_MESSAGES")
        .unwrap();
    edit(
        &mut owner,
        &events,
        &crate::permissions::action(0, bit),
        "Native editor",
        "0",
    )
    .await?;
    if owner.dialog.second != "2" {
        return Err(ApiError::local(
            "acceptance",
            "Native permission toggle changed incorrect bits",
        ));
    }
    edit(&mut owner, &events, "Save role", "Native editor", "2").await?;
    owner
        .command(Command::Action("Roles".into()), events.clone())
        .await?;
    let role = owner
        .dialog
        .rows
        .iter()
        .find(|r| r["name"] == "Native editor")
        .and_then(|r| r["id"].as_str())
        .and_then(|v| v.parse::<Uuid>().ok())
        .ok_or_else(|| ApiError::local("acceptance", "Native created role missing"))?;
    let managed = owner
        .dialog
        .rows
        .iter()
        .find(|r| r["managed"] == true)
        .and_then(|r| r["id"].as_str())
        .and_then(|v| v.parse::<Uuid>().ok())
        .ok_or_else(|| ApiError::local("acceptance", "Managed role missing"))?;
    owner
        .command(Command::DialogRow(managed), events.clone())
        .await?;
    if !owner.dialog.read_only
        || edit(&mut owner, &events, "Save role", "forbidden", "0")
            .await
            .is_ok()
    {
        return Err(ApiError::local("acceptance", "Managed role was editable"));
    }
    owner
        .command(Command::Action("Members".into()), events.clone())
        .await?;
    owner
        .command(Command::DialogRow(id), events.clone())
        .await?;
    edit(&mut owner, &events, "Assign role", "", "").await?;
    if owner.dialog.kind != "member-role-assign"
        || !owner
            .dialog
            .rows
            .iter()
            .any(|row| row["id"] == role.to_string() && row["name"] == "Native editor")
    {
        return Err(ApiError::local(
            "acceptance",
            "Native named member-role picker missing",
        ));
    }
    owner
        .command(Command::DialogRow(role), events.clone())
        .await?;
    let denied: Result<Value, ApiError> = second
        .mutate(
            reqwest::Method::PATCH,
            &format!("roles/{role}"),
            Some(json!({"permissions":1073741824})),
        )
        .await;
    if denied.as_ref().is_ok() || denied.as_ref().is_err_and(|e| e.status != 403) {
        return Err(ApiError::local(
            "acceptance",
            "Member could escalate permissions",
        ));
    }
    // Disable slowmode, then exercise moderator deletion and permission enforcement.
    owner
        .command(Command::Action("Manage channels".into()), events.clone())
        .await?;
    owner
        .command(Command::DialogRow(channel.id), events.clone())
        .await?;
    edit(&mut owner, &events, "Slowmode settings", "", "").await?;
    edit(
        &mut owner,
        &events,
        "Save slowmode",
        "0",
        "Synthetic all clear",
    )
    .await?;
    let spam = second
        .send_message(
            Scope::Channel(channel.id),
            "Synthetic moderation spam",
            Uuid::new_v4(),
            None,
            &[],
        )
        .await?;
    owner
        .command(
            Command::SelectScope(Scope::Channel(channel.id)),
            events.clone(),
        )
        .await?;
    owner
        .command(
            Command::MessageAction {
                message: spam.id,
                action: "menu".into(),
            },
            events.clone(),
        )
        .await?;
    if !owner
        .dialog
        .actions
        .iter()
        .any(|a| a == "Delete as moderator")
    {
        return Err(ApiError::local(
            "acceptance",
            "Native moderator message menu missing",
        ));
    }
    edit(&mut owner, &events, "Delete as moderator", "", "").await?;
    edit(&mut owner, &events, "Delete message", "Synthetic spam", "").await?;
    let deleted: Message = second.get(&format!("messages/{}", spam.id)).await?;
    if deleted.deleted_at.is_none() || deleted.content.is_some() {
        return Err(ApiError::local(
            "acceptance",
            "Moderator deletion did not redact canonical message",
        ));
    }
    owner
        .command(Command::Action("Members".into()), events.clone())
        .await?;
    owner
        .command(Command::DialogRow(id), events.clone())
        .await?;
    edit(&mut owner, &events, "Kick", "", "Synthetic warning").await?;
    let revoked: Result<Value, ApiError> = second
        .get(&format!("channels/{}/messages", channel.id))
        .await;
    if revoked.is_ok() || revoked.as_ref().is_err_and(|e| e.status != 404) {
        return Err(ApiError::local(
            "acceptance",
            "Kick did not revoke channel access",
        ));
    }
    let _: Value = second
        .mutate(reqwest::Method::POST, &format!("invites/{code}/join"), None)
        .await?;
    owner
        .command(Command::Action("Members".into()), events.clone())
        .await?;
    let member_id = owner
        .dialog
        .rows
        .iter()
        .find(|r| r["user"]["id"] == bob.id.to_string())
        .and_then(|r| r["id"].as_str())
        .and_then(|v| v.parse().ok())
        .ok_or_else(ApiError::cancelled)?;
    owner
        .command(Command::DialogRow(member_id), events.clone())
        .await?;
    edit(&mut owner, &events, "Ban", "", "Synthetic raid").await?;
    let blocked: Result<Value, ApiError> = second
        .mutate(reqwest::Method::POST, &format!("invites/{code}/join"), None)
        .await;
    if blocked.is_ok() || blocked.as_ref().is_err_and(|e| e.status != 403) {
        return Err(ApiError::local(
            "acceptance",
            "Ban could be bypassed by invitation",
        ));
    }
    owner
        .command(Command::Action("Bans".into()), events.clone())
        .await?;
    let ban = owner
        .dialog
        .rows
        .iter()
        .find(|r| r["user"]["id"] == bob.id.to_string())
        .and_then(|r| r["id"].as_str())
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| ApiError::local("acceptance", "Native ban list missing"))?;
    owner
        .command(Command::DialogRow(ban), events.clone())
        .await?;
    edit(&mut owner, &events, "Unban", "", "Synthetic appeal").await?;
    let _: Value = second
        .mutate(reqwest::Method::POST, &format!("invites/{code}/join"), None)
        .await?;
    owner
        .command(Command::Action("Audit log".into()), events.clone())
        .await?;
    while owner.dialog.next_cursor.is_some() && owner.dialog.rows.len() < 512 {
        edit(&mut owner, &events, "More audit entries", "", "").await?;
    }
    for reason in [
        "Synthetic cool down",
        "Synthetic review complete",
        "Synthetic burst review",
        "Synthetic all clear",
        "Synthetic spam",
        "Synthetic warning",
        "Synthetic raid",
        "Synthetic appeal",
    ] {
        if !owner
            .dialog
            .rows
            .iter()
            .any(|r| r["metadata_safe"]["reason"] == reason)
        {
            return Err(ApiError::local(
                "acceptance",
                &format!("Native audit missing {reason}"),
            ));
        }
    }
    for path in ["bans", "audit-logs"] {
        let denied: Result<Value, ApiError> =
            second.get(&format!("servers/{}/{path}", server.id)).await;
        if denied.is_ok() || denied.as_ref().is_err_and(|e| e.status != 403) {
            return Err(ApiError::local(
                "acceptance",
                "Member could read protected moderation notes",
            ));
        }
    }
    println!(
        "PASS: native admin handlers category/create/rename/picker/collapse/delete/order, exact permissions/managed role/assign/no escalation, timeout/clear, unread restart, moderator delete, kick/ban/unban/audit and protected reasons"
    );
    Ok(())
}
async fn edit(
    w: &mut Worker,
    events: &mpsc::Sender<realtime::Event>,
    action: &str,
    field: &str,
    second: &str,
) -> Result<(), ApiError> {
    w.command(
        Command::DialogAction {
            action: action.into(),
            field: field.into(),
            second: second.into(),
        },
        events.clone(),
    )
    .await
}
