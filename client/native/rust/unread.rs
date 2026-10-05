//! Canonical read counters and bounded recent mention badges. Never infer unread by replay count.
use super::*;
use futures_util::StreamExt;
impl Worker {
    pub(super) async fn refresh_unread(&mut self) -> Result<(), ApiError> {
        let mut scopes = self
            .state
            .conversations
            .iter()
            .map(|c| Scope::Conversation(c.id))
            .chain(
                self.state
                    .channels
                    .iter()
                    .filter(|c| c.kind == "text")
                    .map(|c| Scope::Channel(c.id)),
            )
            .collect::<Vec<_>>();
        // Restore counters for communities that are not currently selected too.
        // Channel navigation remains scoped to the selected community.
        let api = self.api.clone();
        let servers = self.state.servers.iter().map(|s| s.id).collect::<Vec<_>>();
        let channels = futures_util::stream::iter(
            servers
                .into_iter()
                .filter(|id| Some(*id) != self.state.server)
                .map(|id| {
                    let api = api.clone();
                    async move {
                        api.get::<Page<Channel>>(&format!("servers/{id}/channels"))
                            .await
                    }
                }),
        )
        .buffered(6)
        .collect::<Vec<_>>()
        .await;
        for result in channels {
            match result {
                Ok(page) => scopes.extend(
                    page.items
                        .into_iter()
                        .filter(|c| c.kind == "text")
                        .map(|c| Scope::Channel(c.id)),
                ),
                Err(e) if matches!(e.status, 403 | 404) => {}
                Err(e) => return Err(e),
            }
        }
        let valid = scopes
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        self.state.unread.retain(|scope, _| valid.contains(scope));
        self.state.mentions.retain(|scope, _| valid.contains(scope));
        let api = self.api.clone();
        let results = futures_util::stream::iter(scopes.into_iter().map(|scope| {
            let api = api.clone();
            async move {
                (
                    scope,
                    api.get::<Value>(&format!("{}/read-state", scope.path()))
                        .await,
                )
            }
        }))
        .buffered(6)
        .collect::<Vec<_>>()
        .await;
        for (scope, result) in results {
            match result {
                Ok(value) => self.apply_read_counter(scope, value).await?,
                Err(e) if matches!(e.status, 403 | 404) => {
                    self.state.unread.remove(&scope);
                    self.state.mentions.remove(&scope);
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
    pub(super) async fn refresh_scope_unread(&mut self, scope: Scope) -> Result<(), ApiError> {
        let value: Value = self
            .api
            .get(&format!("{}/read-state", scope.path()))
            .await?;
        self.apply_read_counter(scope, value).await
    }
    async fn apply_read_counter(&mut self, scope: Scope, value: Value) -> Result<(), ApiError> {
        let count = value["unread_count"]
            .as_u64()
            .unwrap_or(0)
            .min(i32::MAX as u64) as u32;
        if count == 0 {
            self.state.unread.remove(&scope);
            self.state.mentions.remove(&scope);
            return Ok(());
        }
        self.state.unread.insert(scope, count);
        let mut messages: Page<Message> = self
            .api
            .get(&format!("{}/messages?limit=100", scope.path()))
            .await?;
        messages.items.sort_by_key(|m| (m.created_at, m.id));
        let mentions = self
            .state
            .user
            .as_ref()
            .map(|u| {
                messages
                    .items
                    .iter()
                    .rev()
                    .filter(|m| {
                        m.author_id != Some(u.id) && m.deleted_at.is_none() && !m.is_deleted
                    })
                    .take(count as usize)
                    .filter(|m| {
                        crate::notification_policy::direct_mention(
                            m.content.as_deref().unwrap_or_default(),
                            &u.username,
                        )
                    })
                    .count()
            })
            .unwrap_or(0);
        self.state.mentions.insert(scope, mentions as u32);
        Ok(())
    }
    pub(super) async fn mark_visible_read(&mut self) -> Result<(), ApiError> {
        if !self.view_visible.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(());
        }
        if let (Some(scope), Some(last)) = (self.state.scope, self.state.messages.last()) {
            if self.last_read.get(&scope) == Some(&last.id) {
                return Ok(());
            }
            let id = last.id;
            let _: Value = self
                .api
                .mutate(
                    reqwest::Method::PUT,
                    &format!("{}/read-state", scope.path()),
                    Some(json!({"last_read_message_id":id})),
                )
                .await?;
            self.last_read.insert(scope, id);
            self.refresh_scope_unread(scope).await?;
        }
        Ok(())
    }
}
