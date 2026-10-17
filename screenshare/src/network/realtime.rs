use super::api::ApiClient;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashSet, VecDeque},
    sync::Arc,
    time::Duration,
};
use tokio::sync::{mpsc, watch};
use tokio_tungstenite::tungstenite::{
    Message, client::IntoClientRequest, http::HeaderValue, protocol::WebSocketConfig,
};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

#[derive(Clone, Deserialize, Serialize)]
pub struct Envelope {
    pub version: u8,
    pub event_id: Uuid,
    #[serde(rename = "type")]
    pub kind: String,
    pub sequence: u64,
    pub occurred_at: String,
    pub data: Value,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Apply,
    Duplicate,
    Gap { expected: u64, received: u64 },
    Invalid,
}
#[derive(Default)]
pub struct Sequencer {
    cursor: u64,
    seen: HashSet<Uuid>,
    order: VecDeque<Uuid>,
}
impl Sequencer {
    pub fn cursor(&self) -> u64 {
        self.cursor
    }
    pub fn reset(&mut self, cursor: u64) {
        self.cursor = cursor;
        self.seen.clear();
        self.order.clear();
    }
    pub fn process(&mut self, event: &Envelope) -> Decision {
        const TYPES: &[&str] = &[
            "connection.ready",
            "connection.error",
            "connection.heartbeat",
            "connection.resync_required",
            "presence.changed",
            "typing.started",
            "typing.stopped",
            "friend.requested",
            "friend.request.accepted",
            "friend.request.rejected",
            "friend.removed",
            "user.blocked",
            "user.profile_updated",
            "conversation.created",
            "conversation.updated",
            "message.created",
            "message.updated",
            "message.deleted",
            "message.pin_updated",
            "reaction.added",
            "reaction.removed",
            "read_state.updated",
            "server.updated",
            "member.joined",
            "member.updated",
            "member.left",
            "channel.created",
            "channel.updated",
            "channel.deleted",
            "role.updated",
            "call.state_changed",
            "voice_channel.membership_changed",
        ];
        if event.version != 1
            || !TYPES.contains(&event.kind.as_str())
            || !event.data.is_object()
            || chrono::DateTime::parse_from_rfc3339(&event.occurred_at).is_err()
        {
            return Decision::Invalid;
        }
        if self.seen.contains(&event.event_id)
            || (event.sequence > 0 && event.sequence <= self.cursor)
        {
            return Decision::Duplicate;
        }
        if event.sequence > 0 && event.sequence != self.cursor + 1 {
            return Decision::Gap {
                expected: self.cursor + 1,
                received: event.sequence,
            };
        }
        if event.sequence > 0 {
            self.cursor = event.sequence
        }
        self.seen.insert(event.event_id);
        self.order.push_back(event.event_id);
        while self.order.len() > 4096 {
            if let Some(id) = self.order.pop_front() {
                self.seen.remove(&id);
            }
        }
        Decision::Apply
    }
}
#[derive(Clone)]
pub enum Event {
    State(u64, String),
    Envelope(u64, Envelope),
    Resync(u64, Option<u64>),
}
impl Event {
    pub fn epoch(&self) -> u64 {
        match self {
            Self::State(epoch, _) | Self::Envelope(epoch, _) | Self::Resync(epoch, _) => *epoch,
        }
    }
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn emit(events: &mpsc::Sender<Event>, event: Event, cancel: &CancellationToken) -> bool {
    tokio::select! {
        biased;
        _ = cancel.cancelled() => false,
        result = events.send(event) => result.is_ok(),
    }
}

async fn send(socket: &mut Socket, message: Message, cancel: &CancellationToken) -> bool {
    tokio::select! {
        biased;
        _ = cancel.cancelled() => false,
        result = tokio::time::timeout(Duration::from_secs(5), socket.send(message)) => matches!(result, Ok(Ok(()))),
    }
}

fn retry_delay(attempt: u32) -> Duration {
    Duration::from_millis(250 * 2u64.pow(attempt.saturating_sub(1).min(6)))
}

async fn reconnect_wait(attempt: &mut u32, cancel: &CancellationToken, minimum: Duration) -> bool {
    *attempt = attempt.saturating_add(1);
    tokio::select! {
        biased;
        _ = cancel.cancelled() => false,
        _ = tokio::time::sleep(retry_delay(*attempt).max(minimum)) => true,
    }
}

pub async fn run(
    api: Arc<ApiClient>,
    cancel: CancellationToken,
    events: mpsc::Sender<Event>,
    mut commands: mpsc::Receiver<Value>,
    mut applied: watch::Receiver<u64>,
) {
    let epoch = api.epoch();
    let mut sequencer = Sequencer::default();
    let mut attempt = 0u32;
    let mut renew = false;
    while !cancel.is_cancelled() && api.epoch() == epoch {
        // A received event is not necessarily applied. Replay from the committed
        // application cursor after transport loss, including pending REST work.
        sequencer.reset(*applied.borrow());
        if !emit(
            &events,
            Event::State(
                epoch,
                if attempt == 0 {
                    "connecting"
                } else {
                    "reconnecting"
                }
                .into(),
            ),
            &cancel,
        )
        .await
        {
            return;
        }
        // Transport loss does not invalidate fresh credentials. Only expiry or
        // the server's explicit authentication rejection needs an auth round trip.
        let token = tokio::select! {
            biased;
            _ = cancel.cancelled() => return,
            value = api.realtime_token(renew) => value,
        };
        let token = match token {
            Ok(token) => {
                renew = false;
                token
            }
            Err(error) => {
                if api.epoch() != epoch
                    || matches!(error.code.as_str(), "unauthenticated" | "cancelled")
                    || matches!(error.status, 401 | 403)
                {
                    break;
                }
                if !(error.status == 0 || error.status == 429 || error.status >= 500) {
                    break;
                }
                // A temporary refresh outage must not permanently stop realtime.
                let minimum = Duration::from_secs(error.retry_after_seconds.unwrap_or(0).min(300));
                if !reconnect_wait(&mut attempt, &cancel, minimum).await {
                    return;
                }
                continue;
            }
        };
        if api.epoch() != epoch {
            break;
        }
        let mut url = api.endpoints.realtime.clone();
        url.query_pairs_mut()
            .append_pair("after", &sequencer.cursor().to_string());
        let mut request = match url.as_str().into_client_request() {
            Ok(value) => value,
            Err(_) => break,
        };
        let protocols = format!("orbitchat.v1, orbitchat.token.{token}");
        let Ok(protocols) = HeaderValue::from_str(&protocols) else {
            break;
        };
        request
            .headers_mut()
            .insert("Sec-WebSocket-Protocol", protocols);
        request
            .headers_mut()
            .insert("Origin", HeaderValue::from_static("orbitchat://app"));
        let config = WebSocketConfig::default()
            .max_message_size(Some(1024 * 1024))
            .max_frame_size(Some(256 * 1024));
        let connection = tokio::select! {
            biased;
            _ = cancel.cancelled() => return,
            // Disable Nagle for small interactive typing, ACK and presence frames.
            value = tokio::time::timeout(Duration::from_secs(15), tokio_tungstenite::connect_async_with_config(request, Some(config), true)) => value,
        };
        match connection {
            Ok(Ok((mut socket, _))) => {
                let mut heartbeat = tokio::time::interval(Duration::from_secs(20));
                heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                // A successful upgrade without connection.ready is not a ready
                // session. After readiness, allow three server heartbeat periods.
                let mut silence = Duration::from_secs(15);
                let watchdog = tokio::time::sleep(silence);
                tokio::pin!(watchdog);
                loop {
                    tokio::select! {
                        _ = cancel.cancelled() => {
                            let _ = tokio::time::timeout(Duration::from_secs(1), socket.close(None)).await;
                            return;
                        },
                        _ = &mut watchdog => break,
                        _ = heartbeat.tick() => {
                            if !send(&mut socket, Message::Text(json!({"op":"heartbeat","request_id":Uuid::new_v4()}).to_string().into()), &cancel).await { break; }
                        },
                        result = applied.changed() => {
                            if result.is_err() { return; }
                            let sequence = *applied.borrow_and_update();
                            // A canonical resync may commit the server's baseline
                            // past this socket's received cursor.
                            if sequence > sequencer.cursor() { sequencer.reset(sequence); }
                            if sequence > 0 && !send(&mut socket, Message::Text(json!({"op":"ack","sequence":sequence,"request_id":Uuid::new_v4()}).to_string().into()), &cancel).await { break; }
                        },
                        command = commands.recv() => {
                            let Some(mut value) = command else { return; };
                            value["request_id"] = Uuid::new_v4().to_string().into();
                            if !send(&mut socket, Message::Text(value.to_string().into()), &cancel).await { break; }
                        },
                        // Bound uncommitted envelopes as well as the event channel.
                        frame = socket.next(), if sequencer.cursor().saturating_sub(*applied.borrow()) < 512 => {
                            match frame {
                                Some(Ok(Message::Text(text))) => {
                                    let Ok(event) = serde_json::from_str::<Envelope>(&text) else { continue; };
                                    let decision = sequencer.process(&event);
                                    if decision == Decision::Invalid { continue; }
                                    watchdog.as_mut().reset(tokio::time::Instant::now() + silence);
                                    if event.kind == "connection.resync_required" {
                                        let current = event.data.get("current_sequence").and_then(Value::as_u64);
                                        if !emit(&events, Event::Resync(epoch, current), &cancel).await { return; }
                                        break;
                                    }
                                    match decision {
                                        Decision::Apply => {
                                            if event.kind == "connection.ready" {
                                                attempt = 0;
                                                let seconds = event.data.get("heartbeat_interval_seconds").and_then(Value::as_u64).unwrap_or(20).clamp(5, 120);
                                                heartbeat = tokio::time::interval(Duration::from_secs(seconds));
                                                heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                                                silence = Duration::from_secs(seconds * 3);
                                                watchdog.as_mut().reset(tokio::time::Instant::now() + silence);
                                                if !emit(&events, Event::State(epoch, "connected".into()), &cancel).await { return; }
                                            }
                                            if !emit(&events, Event::Envelope(epoch, event), &cancel).await { return; }
                                        },
                                        Decision::Gap { .. } => {
                                            if !emit(&events, Event::Resync(epoch, None), &cancel).await { return; }
                                            break;
                                        },
                                        Decision::Duplicate | Decision::Invalid => {},
                                    }
                                },
                                Some(Ok(Message::Ping(value))) => {
                                    if !send(&mut socket, Message::Pong(value), &cancel).await { break; }
                                },
                                Some(Ok(Message::Close(frame))) => {
                                    if frame.is_some_and(|frame| u16::from(frame.code) == 4401) { renew = true; }
                                    break;
                                },
                                Some(Err(_)) | None => break,
                                _ => {},
                            }
                        }
                    }
                    if api.epoch() != epoch {
                        return;
                    }
                }
            }
            Ok(Err(tokio_tungstenite::tungstenite::Error::Http(response)))
                if response.status() == 401 =>
            {
                renew = true;
            }
            _ => {}
        }
        if !emit(&events, Event::State(epoch, "reconnecting".into()), &cancel).await {
            return;
        }
        if !reconnect_wait(&mut attempt, &cancel, Duration::ZERO).await {
            return;
        }
    }
    let _ = emit(&events, Event::State(epoch, "disconnected".into()), &cancel).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(sequence: u64) -> Envelope {
        Envelope {
            version: 1,
            event_id: Uuid::new_v4(),
            kind: "message.created".into(),
            sequence,
            occurred_at: "2026-10-04T00:00:00Z".into(),
            data: json!({}),
        }
    }
    #[test]
    fn durable_cursor_deduplicates_and_rejects_gaps() {
        let mut state = Sequencer::default();
        let first = event(1);
        assert_eq!(state.process(&first), Decision::Apply);
        assert_eq!(state.process(&first), Decision::Duplicate);
        assert_eq!(state.cursor(), 1);
        assert_eq!(
            state.process(&event(3)),
            Decision::Gap {
                expected: 2,
                received: 3
            }
        );
        assert_eq!(state.cursor(), 1);
    }
    #[test]
    fn ephemeral_and_invalid_events_do_not_advance_durable_cursor() {
        let mut state = Sequencer::default();
        let mut input = event(0);
        input.kind = "typing.started".into();
        assert_eq!(state.process(&input), Decision::Apply);
        assert_eq!(state.cursor(), 0);
        input.version = 2;
        assert_eq!(state.process(&input), Decision::Invalid);
    }
    #[test]
    fn new_account_resets_cursor_and_dedup_history() {
        let mut state = Sequencer::default();
        let first = event(1);
        state.process(&first);
        state.reset(0);
        assert_eq!(state.process(&first), Decision::Apply);
    }
}
