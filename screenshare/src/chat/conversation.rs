//! Reply drafts and ephemeral typing state, isolated per conversation.
use super::*;
impl ChatController {
    pub(super) fn quote_label(&self, id: i32) -> String {
        if self.hidden_messages.contains(&(self.active.clone(), id)) {
            return "Message unavailable".into();
        }
        self.backend
            .messages(&self.active)
            .iter()
            .find(|m| m.id == id)
            .map(Self::format_quote)
            .unwrap_or_else(|| "Message unavailable".into())
    }
    fn format_quote(message: &Message) -> String {
        let body = if message.body.is_empty() {
            message.attachment.as_ref().map_or("", |file| file.name.as_str())
        } else {
            message.body.as_str()
        };
        format!(
            "{}: {}",
            if message.outgoing { "You" } else { &message.author },
            body.chars()
                .take(100)
                .map(|c| if matches!(c, '\n' | '\r') { ' ' } else { c })
                .collect::<String>()
        )
    }
    fn begin_reply(&mut self, id: i32) -> Result<String, String> {
        if self.backend.is_sending(&self.active) {
            return Err("Wait for the pending message before replying.".into());
        }
        let message = self
            .visible_messages()
            .into_iter()
            .find(|m| m.id == id)
            .ok_or("Message no longer available.")?;
        self.cancel_edit();
        self.draft().reply_to = Some(id);
        self.status.clear();
        Ok(Self::format_quote(&message))
    }
    pub(super) fn stop_typing(&mut self) {
        if let Some((contact, _, _)) = self.local_typing.take() {
            let _ = self.backend.set_typing(&contact, false);
        }
    }
    pub(super) fn update_typing(&mut self, has_text: bool) {
        if !has_text || self.draft().editing.is_some() {
            self.stop_typing();
            return;
        }
        let now = Instant::now();
        let send = self.local_typing.as_ref().is_none_or(|(id, _, sent)| {
            id != &self.active || now.duration_since(*sent).as_secs() >= 2
        });
        if send {
            let _ = self.backend.set_typing(&self.active, true);
            self.local_typing = Some((self.active.clone(), now, now));
        } else if let Some((_, last, _)) = &mut self.local_typing {
            *last = now;
        }
    }
    pub(super) fn expire_typing(&mut self) -> bool {
        let before = self.typing.len();
        self.typing.retain(|_, time| time.elapsed().as_secs() < 6);
        if self
            .local_typing
            .as_ref()
            .is_some_and(|(_, time, _)| !self.viewing || time.elapsed().as_secs() >= 4)
        {
            self.stop_typing();
        }
        before != self.typing.len()
    }
}
pub(super) fn setup(app: &AppWindow, state: Rc<RefCell<ChatController>>) {
    let weak = app.as_weak();
    let shared = state.clone();
    app.on_chat_reply_message(move |id| {
        if let Some(app) = weak.upgrade() {
            let mut s = shared.borrow_mut();
            let was_editing = s.draft().editing.is_some();
            match s.begin_reply(id) {
                Ok(_) if was_editing => s.publish(&app),
                Ok(label) => app.set_chat_reply_label(label.into()),
                Err(error) => s.status = error,
            }
            app.set_chat_status(s.status.clone().into());
        }
    });
    let weak = app.as_weak();
    app.on_chat_cancel_reply(move || {
        if let Some(app) = weak.upgrade() {
            let mut s = state.borrow_mut();
            s.draft().reply_to = None;
            app.set_chat_reply_label("".into());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reply_draft_is_scoped_survives_edit_and_rejects_deleted_target() {
        let mut state = ChatController::new(Box::new(DemoBackend::new()));
        state.select("alex").unwrap();
        state.begin_reply(1).unwrap();
        state.draft().text = "answer".into();
        state.select("mika").unwrap();
        assert_eq!(state.draft().reply_to, None);
        state.select("alex").unwrap();
        state.begin_edit(2).unwrap();
        state.cancel_edit();
        assert_eq!(state.draft().reply_to, Some(1));
        assert_eq!(state.draft().text, "answer");
        state.send("answer").unwrap();
        let sent = state.backend.messages("alex").last().unwrap().clone();
        assert_eq!(state.backend.reply_to("alex", sent.id), Some(1));
        assert_eq!(state.draft().reply_to, None);
        state.begin_reply(2).unwrap();
        state.delete(2).unwrap();
        assert!(state.send("preserve this").is_err());
        assert_eq!(state.draft().text, "preserve this");
    }
    #[test]
    fn typing_and_receipts_are_explicit_scoped_expiring_and_reset() {
        let mut state = ChatController::new(Box::new(DemoBackend::new()));
        state.viewing = true;
        state
            .receive(ChatEvent::TypingChanged {
                contact_id: "unknown".into(),
                typing: true,
            })
            .unwrap();
        assert!(state.typing.is_empty());
        state
            .receive(ChatEvent::TypingChanged {
                contact_id: "mika".into(),
                typing: true,
            })
            .unwrap();
        assert!(state.typing.contains_key("mika"));
        state.typing.insert(
            "mika".into(),
            Instant::now() - std::time::Duration::from_secs(7),
        );
        assert!(state.expire_typing());
        state.update_typing(true);
        let sent = state.local_typing.as_ref().unwrap().2;
        state.update_typing(true);
        assert_eq!(state.local_typing.as_ref().unwrap().2, sent);
        state.select("mika").unwrap();
        assert!(state.local_typing.is_none());
        state
            .receive(ChatEvent::MessagesRead {
                conversation: "mika".into(),
                message_ids: vec![2],
            })
            .unwrap();
        assert!(state.read_messages.is_empty());
        state
            .receive(ChatEvent::MessagesRead {
                conversation: "alex".into(),
                message_ids: vec![1, 2],
            })
            .unwrap();
        assert_eq!(state.read_messages.len(), 1);
        state.receive(ChatEvent::Reset).unwrap();
        assert!(state.read_messages.is_empty());
        assert!(state.typing.is_empty());
    }
}
