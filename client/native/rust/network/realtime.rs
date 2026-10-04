use super::api::ApiClient;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashSet, VecDeque},
    sync::Arc,
    time::Duration,
};
use tokio::sync::mpsc;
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
    Resync(u64),
}
impl Event {
    pub fn epoch(&self) -> u64 {
        match self {
            Self::State(epoch, _) | Self::Envelope(epoch, _) | Self::Resync(epoch) => *epoch,
        }
    }
}

pub async fn run(
    api: Arc<ApiClient>,
    cancel: CancellationToken,
    events: mpsc::Sender<Event>,
    mut commands: mpsc::Receiver<Value>,
) {
    let epoch = api.epoch();
    let mut sequencer = Sequencer::default();
    let mut attempt = 0u32;
    while !cancel.is_cancelled() && api.epoch() == epoch {
        let token = match api.realtime_token(attempt > 0).await {
            Ok(token) => token,
            Err(_) => break,
        };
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
        let _ = events
            .send(Event::State(
                epoch,
                if attempt == 0 {
                    "connecting"
                } else {
                    "reconnecting"
                }
                .into(),
            ))
            .await;
        let config = WebSocketConfig::default()
            .max_message_size(Some(1024 * 1024))
            .max_frame_size(Some(256 * 1024));
        let connection = tokio::select! {_=cancel.cancelled()=>break,value=tokio::time::timeout(Duration::from_secs(15),tokio_tungstenite::connect_async_with_config(request,Some(config),false))=>value};
        if let Ok(Ok((mut socket, _))) = connection {
            let mut heartbeat = tokio::time::interval(Duration::from_secs(20));
            heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    _=cancel.cancelled()=>{let _=tokio::time::timeout(Duration::from_secs(1),socket.close(None)).await;return},
                    _=heartbeat.tick()=>{if socket.send(Message::Text(json!({"op":"heartbeat","request_id":Uuid::new_v4()}).to_string().into())).await.is_err(){break}},
                    command=commands.recv()=>{match command{Some(mut value)=>{value["request_id"]=Uuid::new_v4().to_string().into();if socket.send(Message::Text(value.to_string().into())).await.is_err(){break}},None=>return}},
                    frame=socket.next()=>{
                        match frame{
                            Some(Ok(Message::Text(text)))=>{
                                let Ok(event)=serde_json::from_str::<Envelope>(&text)else{continue};
                                let decision=sequencer.process(&event);
                                if decision==Decision::Invalid{continue}
                                if event.kind=="connection.resync_required"{if let Some(current)=event.data.get("current_sequence").and_then(Value::as_u64){sequencer.reset(current);}let _=events.send(Event::Resync(epoch)).await;break}
                                match decision{
                                    Decision::Apply=>{
                                        if event.kind=="connection.ready"{attempt=0;if let Some(seconds)=event.data.get("heartbeat_interval_seconds").and_then(Value::as_u64){heartbeat=tokio::time::interval(Duration::from_secs(seconds.clamp(5,60)));heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);}let _=events.send(Event::State(epoch,"connected".into())).await;}
                                        let durable=event.sequence>0;
                                        if events.send(Event::Envelope(epoch,event)).await.is_err(){return}
                                        if durable&&socket.send(Message::Text(json!({"op":"ack","sequence":sequencer.cursor(),"request_id":Uuid::new_v4()}).to_string().into())).await.is_err(){break}
                                    },
                                    Decision::Gap{..}=>{let _=events.send(Event::Resync(epoch)).await;break},
                                    Decision::Duplicate|Decision::Invalid=>{},
                                }
                            },
                            Some(Ok(Message::Ping(value)))=>{if socket.send(Message::Pong(value)).await.is_err(){break}},
                            Some(Ok(Message::Close(_)))|Some(Err(_))|None=>break,
                            _=>{},
                        }
                    }
                }
                if api.epoch() != epoch {
                    return;
                }
            }
        }
        attempt = attempt.saturating_add(1);
        let delay = Duration::from_millis(250 * 2u64.pow(attempt.min(6)));
        tokio::select! {_=cancel.cancelled()=>break,_=tokio::time::sleep(delay)=>{}}
    }
    let _ = events
        .send(Event::State(epoch, "disconnected".into()))
        .await;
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
