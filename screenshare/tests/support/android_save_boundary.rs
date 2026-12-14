//! Owned SAF replacement for headless Android callback acceptance only.
use std::sync::{mpsc, Mutex};
pub struct Save {
    pub payload: serde_json::Value,
    pub bytes: Vec<u8>,
    pub reply: mpsc::Sender<Result<Option<String>, String>>,
}
static SAVES: Mutex<Option<mpsc::Sender<Save>>> = Mutex::new(None);
pub fn install() -> mpsc::Receiver<Save> {
    let (sender, receiver) = mpsc::channel();
    *SAVES.lock().unwrap() = Some(sender);
    receiver
}
pub fn wait(action: &str, payload: &str) -> Result<Option<String>, String> {
    assert_eq!(action, "save");
    let payload: serde_json::Value = serde_json::from_str(payload).unwrap();
    let bytes = std::fs::read(payload["path"].as_str().unwrap()).unwrap();
    let (reply, response) = mpsc::channel();
    SAVES
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .send(Save {
            payload,
            bytes,
            reply,
        })
        .unwrap();
    response.recv().unwrap()
}
