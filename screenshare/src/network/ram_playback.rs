//! One revocable loopback source. Compressed media blocks live only in bounded RAM.
//! The decoder never receives API credentials, remote URLs or filesystem paths.
use super::*;
use sha2::{Digest, Sha256};
use std::{collections::VecDeque, sync::atomic::AtomicBool};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{Notify, OnceCell},
    task::JoinSet,
};

const BLOCK: u64 = 1024 * 1024;
const CACHE_BLOCKS: usize = 16;
static SOURCES: std::sync::OnceLock<std::sync::Mutex<HashMap<String, std::sync::Weak<Source>>>> =
    std::sync::OnceLock::new();

pub fn is_ram_playback(value: &str) -> bool {
    SOURCES
        .get()
        .is_some_and(|sources| sources.lock().unwrap().contains_key(value))
}

/// Decoder EOF is authoritative even when an elementary stream has no duration.
pub fn clear_playback_cache(value: &str) {
    let source = SOURCES.get().and_then(|sources| {
        sources
            .lock()
            .unwrap()
            .get(value)
            .and_then(std::sync::Weak::upgrade)
    });
    if let Some(source) = source {
        source.clear();
    }
}

#[derive(Deserialize, Serialize)]
struct Metadata {
    size: u64,
    etag: String,
    block_size: u64,
    #[serde(default)]
    mode: String,
    #[serde(default)]
    duration_ms: u64,
}

struct Source {
    api: ApiClient,
    id: Uuid,
    metadata: OnceCell<Metadata>,
    poster: bool,
    blocks: Mutex<VecDeque<(u64, Arc<Vec<u8>>)>>,
    paused: AtomicBool,
    wake: Notify,
    cancel: CancellationToken,
    cleared: AtomicBool,
    runtime: tokio::runtime::Handle,
}

pub struct RamPlayback {
    pub url: String,
    source: Arc<Source>,
}
impl RamPlayback {
    /// Called inside the client's worker runtime; binding never performs network I/O.
    pub fn start(api: ApiClient, id: Uuid, filename: &str) -> Result<Self, String> {
        Self::open(api, id, filename, false)
    }

    pub fn poster(api: ApiClient, id: Uuid, filename: &str) -> Result<Self, String> {
        Self::open(api, id, filename, true)
    }

    fn open(api: ApiClient, id: Uuid, filename: &str, poster: bool) -> Result<Self, String> {
        let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .map_err(|_| "Could not prepare private playback source")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "Could not prepare playback socket")?;
        let address = listener
            .local_addr()
            .map_err(|_| "Playback address unavailable")?;
        let suffix = super::file_transfer::preview_suffix(filename);
        let path = format!("/{}/{id}{suffix}", Uuid::new_v4());
        let source = Arc::new(Source {
            api,
            id,
            metadata: OnceCell::new(),
            poster,
            blocks: Mutex::new(VecDeque::new()),
            paused: AtomicBool::new(false),
            wake: Notify::new(),
            cancel: CancellationToken::new(),
            cleared: AtomicBool::new(false),
            runtime: tokio::runtime::Handle::current(),
        });
        let serving = source.clone();
        let expected = path.clone();
        tokio::spawn(async move {
            let Ok(listener) = TcpListener::from_std(listener) else {
                return;
            };
            let session = serving.api.cancel_token().await;
            let slots = Arc::new(Semaphore::new(4));
            let mut tasks = JoinSet::new();
            loop {
                tokio::select! {
                    biased;
                    _=serving.cancel.cancelled()=>break,
                    _=session.cancelled()=>break,
                    Some(_)=tasks.join_next(), if !tasks.is_empty()=>{},
                    accepted=listener.accept()=>{
                        let Ok((socket, peer))=accepted else {break};
                        if !peer.ip().is_loopback() {continue;}
                        let Ok(slot)=slots.clone().try_acquire_owned() else {continue};
                        let source=serving.clone();
                        let path=expected.clone();
                        tasks.spawn(async move {
                            let _slot=slot;
                            let host=address.to_string();
                            tokio::select! {
                                _=source.cancel.cancelled()=>{},
                                _=serve(socket, &path, &host, &source)=>{},
                            }
                        });
                    }
                }
            }
            serving.cancel.cancel();
            tasks.abort_all();
            while tasks.join_next().await.is_some() {}
            serving.blocks.lock().await.clear();
        });
        let url = format!("http://{address}{path}");
        SOURCES
            .get_or_init(Default::default)
            .lock()
            .unwrap()
            .insert(url.clone(), Arc::downgrade(&source));
        Ok(Self { url, source })
    }

    pub fn pause(&self, paused: bool) {
        self.source.paused.store(paused, Ordering::Release);
        if !paused {
            self.source.cleared.store(false, Ordering::Release);
            self.source.wake.notify_waiters();
        }
    }

    pub fn clear(&self) {
        self.source.clear();
    }
}
impl Drop for RamPlayback {
    fn drop(&mut self) {
        self.source.cancel.cancel();
        if let Some(sources) = SOURCES.get() {
            sources.lock().unwrap().remove(&self.url);
        }
    }
}

impl Source {
    fn clear(self: &Arc<Self>) {
        self.paused.store(true, Ordering::Release);
        if self.cleared.swap(true, Ordering::AcqRel) {
            return;
        }
        let source = self.clone();
        self.runtime.spawn(async move {
            source.blocks.lock().await.clear();
        });
    }
    async fn metadata(&self) -> Result<&Metadata, ApiError> {
        self.metadata
            .get_or_try_init(|| async {
                let info: Metadata = self
                    .api
                    .get(&format!(
                        "uploads/{}/playback?compatible={}",
                        self.id,
                        cfg!(target_os = "android")
                    ))
                    .await?;
                if info.block_size != BLOCK
                    || (info.size == 0 && info.mode != "transcode")
                    || info.etag.len() > 128
                {
                    return Err(ApiError::local(
                        "playback_metadata",
                        "Invalid playback metadata",
                    ));
                }
                Ok(info)
            })
            .await
    }

    async fn block(&self, offset: u64, info: &Metadata) -> Result<Arc<Vec<u8>>, ApiError> {
        while self.paused.load(Ordering::Acquire) {
            let wake = self.wake.notified();
            if !self.paused.load(Ordering::Acquire) {
                break;
            }
            tokio::select! { _=self.cancel.cancelled()=>return Err(ApiError::cancelled()), _=wake=>{} }
        }
        // Serialize cache misses so concurrent audio/video readers share one copy.
        let mut blocks = self.blocks.lock().await;
        if let Some(index) = blocks.iter().position(|(start, _)| *start == offset) {
            let found = blocks.remove(index).unwrap();
            let data = found.1.clone();
            blocks.push_back(found);
            return Ok(data);
        }
        // A poster can seek to the MP4 index at EOF, but must never read a
        // whole large movie while the conversation is merely being viewed.
        if self.poster && blocks.len() >= 4 {
            return Err(ApiError::local("poster_limit", "Video preview budget reached"));
        }
        let end = (offset + BLOCK).min(info.size) - 1;
        let path = format!("uploads/{}/playback/content", self.id);
        let mut result = None;
        for attempt in 0..3 {
            let previous = self
                .api
                .state
                .lock()
                .await
                .token
                .as_ref()
                .map(|t| t.expose_secret().to_owned());
            let reply = self
                .api
                .open_response_slice(
                    Method::GET,
                    &path,
                    None,
                    None,
                    self.api.operation_epoch()?,
                    true,
                    Some((offset, Some(end), &info.etag)),
                )
                .await?;
            if reply.response.status() == StatusCode::UNAUTHORIZED && attempt == 0 {
                drop(reply);
                self.api
                    .refresh(self.api.operation_epoch()?, previous)
                    .await?;
                continue;
            }
            if reply.response.status() != StatusCode::PARTIAL_CONTENT {
                return Err(ApiError::local("playback_http", "Playback access failed"));
            }
            if reply
                .response
                .headers()
                .get(header::CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                != Some(format!("bytes {offset}-{end}/{}", info.size).as_str())
                || reply
                    .response
                    .headers()
                    .get(header::ETAG)
                    .and_then(|v| v.to_str().ok())
                    != Some(info.etag.as_str())
            {
                return Err(ApiError::local(
                    "playback_identity",
                    "Playback range changed",
                ));
            }
            let digest = reply
                .response
                .headers()
                .get("X-Block-SHA256")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_string();
            let mut data = Vec::with_capacity((end - offset + 1) as usize);
            let mut stream = reply.response.bytes_stream();
            let mut failed = false;
            loop {
                let next = tokio::time::timeout(Duration::from_secs(30), stream.next()).await;
                match next {
                    Ok(Some(Ok(bytes)))
                        if data.len() + bytes.len() <= (end - offset + 1) as usize =>
                    {
                        data.extend_from_slice(&bytes)
                    }
                    Ok(None) => break,
                    _ => {
                        failed = true;
                        break;
                    }
                }
            }
            if !failed
                && data.len() as u64 == end - offset + 1
                && format!("{:x}", Sha256::digest(&data)) == digest
            {
                result = Some(Arc::new(data));
                break;
            }
        }
        let data = result.ok_or_else(|| {
            ApiError::local("playback_integrity", "Playback block verification failed")
        })?;
        while blocks.len() >= CACHE_BLOCKS {
            blocks.pop_front();
        }
        blocks.push_back((offset, data.clone()));
        Ok(data)
    }
}

fn selected_range(value: Option<&str>, size: u64) -> Option<(u64, u64, bool)> {
    let Some(value) = value else {
        return Some((0, size - 1, false));
    };
    let (first, last) = value.strip_prefix("bytes=")?.split_once('-')?;
    if last.contains(',') {
        return None;
    }
    let (start, end) = if first.is_empty() {
        let suffix = last.parse::<u64>().ok()?;
        if suffix == 0 {
            return None;
        }
        (size.saturating_sub(suffix), size - 1)
    } else {
        (
            first.parse().ok()?,
            if last.is_empty() {
                size - 1
            } else {
                last.parse::<u64>().ok()?.min(size - 1)
            },
        )
    };
    (start <= end && start < size).then_some((start, end, true))
}

async fn serve(
    mut socket: TcpStream,
    path: &str,
    host: &str,
    source: &Source,
) -> Result<(), ApiError> {
    let io_error = || ApiError::local("playback_socket", "Playback reader disconnected");
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        if request.len() >= 8192 {
            return Err(io_error());
        }
        let byte = tokio::time::timeout(Duration::from_secs(5), socket.read_u8())
            .await
            .map_err(|_| io_error())?
            .map_err(|_| io_error())?;
        request.push(byte);
    }
    let request = std::str::from_utf8(&request).map_err(|_| io_error())?;
    let mut lines = request.split("\r\n");
    let line = lines.next().unwrap_or_default();
    let words: Vec<_> = line.split_whitespace().collect();
    if words.len() != 3 || words[2] != "HTTP/1.1" {
        return Err(io_error());
    }
    let (target, query) = words[1].split_once('?').unwrap_or((words[1], ""));
    let information = target == format!("{path}/info");
    let valid_path = target == path || information;
    let head = words[0] == "HEAD" && valid_path;
    let get = words[0] == "GET" && valid_path;
    let position = if query.is_empty() {
        0.0
    } else {
        query
            .strip_prefix("start=")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|n| n.is_finite() && *n >= 0.0 && *n <= 365.0 * 86400.0)
            .ok_or_else(io_error)?
    };
    let mut range = None;
    let mut valid_host = false;
    for line in lines.filter(|l| !l.is_empty()) {
        let Some((key, value)) = line.split_once(':') else {
            return Err(io_error());
        };
        if key.eq_ignore_ascii_case("origin") {
            return Err(io_error());
        }
        if key.eq_ignore_ascii_case("host") {
            valid_host = value.trim() == host;
        }
        if key.eq_ignore_ascii_case("range") {
            if range.is_some() {
                return Err(io_error());
            }
            range = Some(value.trim());
        }
    }
    if !(get || head) || !valid_host {
        return Err(io_error());
    }
    // Fresh auth for every decoder connection, including a cache-only replay.
    let upload: Upload = source.api.get(&format!("uploads/{}", source.id)).await?;
    if upload.state != "ready" {
        return Err(ApiError::cancelled());
    }
    let info = source.metadata().await?;
    if (info.mode != "transcode" && upload.actual_size != Some(info.size))
        || upload
            .checksum_sha256
            .as_ref()
            .map(|sha| format!("\"playback-v1:{sha}\""))
            != Some(info.etag.clone())
    {
        return Err(ApiError::local(
            "playback_identity",
            "Playback object changed",
        ));
    }
    if information {
        let data = serde_json::to_vec(info).map_err(|_| io_error())?;
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",data.len()).as_bytes()).await.map_err(|_|io_error())?;
        if !head {
            socket.write_all(&data).await.map_err(|_| io_error())?;
        }
        return Ok(());
    }
    if info.mode == "transcode" {
        let reply = source
            .api
            .open_response(
                Method::GET,
                &format!("uploads/{}/playback/transcode?start={position}", source.id),
                None,
                None,
                source.api.operation_epoch()?,
                true,
            )
            .await?;
        if reply.response.status() != StatusCode::OK {
            return Err(ApiError::local(
                "playback_format",
                "Compatible playback failed",
            ));
        }
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n").await.map_err(|_|io_error())?;
        if head {
            return Ok(());
        }
        let mut chunks = reply.response.bytes_stream();
        loop {
            while source.paused.load(Ordering::Acquire) {
                let wake = source.wake.notified();
                if !source.paused.load(Ordering::Acquire) {
                    break;
                }
                wake.await;
            }
            let next = tokio::time::timeout(Duration::from_secs(30), chunks.next())
                .await
                .map_err(|_| io_error())?;
            let Some(chunk) = next else { break };
            let chunk = chunk.map_err(|_| io_error())?;
            socket.write_all(&chunk).await.map_err(|_| io_error())?;
        }
        return Ok(());
    }
    let Some((start, end, partial)) = selected_range(range, info.size) else {
        socket.write_all(format!("HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",info.size).as_bytes()).await.map_err(|_|io_error())?;
        return Ok(());
    };
    let response=format!("HTTP/1.1 {}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nETag: {}\r\nCache-Control: no-store\r\nConnection: close\r\n{}\r\n",
        if partial{"206 Partial Content"}else{"200 OK"},end-start+1,info.etag,
        if partial{format!("Content-Range: bytes {start}-{end}/{}\r\n",info.size)}else{String::new()});
    socket
        .write_all(response.as_bytes())
        .await
        .map_err(|_| io_error())?;
    if head {
        return Ok(());
    }
    let mut position = start;
    while position <= end {
        let offset = position / BLOCK * BLOCK;
        let data = source.block(offset, info).await?;
        let first = (position - offset) as usize;
        let count = (end - position + 1).min(data.len() as u64 - first as u64) as usize;
        tokio::time::timeout(
            Duration::from_secs(30),
            socket.write_all(&data[first..first + count]),
        )
        .await
        .map_err(|_| io_error())?
        .map_err(|_| io_error())?;
        position += count as u64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::vault::MemoryVault;
    use axum::{extract::State, http::HeaderMap, response::IntoResponse, routing::get, Router};

    #[derive(Clone)]
    struct Fixture {
        id: Uuid,
        allowed: Arc<AtomicBool>,
        corrupt: Arc<AtomicBool>,
        reads: Arc<std::sync::atomic::AtomicUsize>,
        data: Option<Arc<Vec<u8>>>,
        size: u64,
    }
    async fn fixture() -> (RamPlayback, Fixture, tokio::task::JoinHandle<()>) {
        fixture_data(None).await
    }
    async fn fixture_data(
        data: Option<Vec<u8>>,
    ) -> (RamPlayback, Fixture, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let state = Fixture {
            id: Uuid::new_v4(),
            allowed: Arc::new(AtomicBool::new(true)),
            corrupt: Arc::new(AtomicBool::new(false)),
            reads: Default::default(),
            size: data.as_ref().map(|d| d.len() as u64).unwrap_or(32 * BLOCK),
            data: data.map(Arc::new),
        };
        let app=Router::new()
            .route("/api/v1/uploads/{id}",get(|State(f):State<Fixture>|async move{
                if !f.allowed.load(Ordering::Acquire){return (StatusCode::NOT_FOUND,axum::Json(json!({}))).into_response();}
                axum::Json(json!({"id":f.id,"state":"ready","filename":"movie.mp4","actual_size":f.size,"checksum_sha256":"a".repeat(64),"voice":null})).into_response()
            }))
            .route("/api/v1/uploads/{id}/playback",get(|State(f):State<Fixture>|async move{axum::Json(json!({"size":f.size,"etag":format!("\"playback-v1:{}\"","a".repeat(64)),"block_size":BLOCK}))}))
            .route("/api/v1/uploads/{id}/playback/content",get(|State(f):State<Fixture>,headers:HeaderMap|async move{
                if !f.allowed.load(Ordering::Acquire){return StatusCode::NOT_FOUND.into_response();}
                let(start,end,_)=selected_range(headers.get("range").and_then(|v|v.to_str().ok()),f.size).unwrap();
                assert!(end-start<BLOCK);
                f.reads.fetch_add(1,Ordering::AcqRel);
                let data=f.data.as_ref().map(|data|data[start as usize..=end as usize].to_vec()).unwrap_or_else(||vec![(start/BLOCK) as u8;(end-start+1) as usize]);
                let digest=if f.corrupt.load(Ordering::Acquire){"0".repeat(64)}else{format!("{:x}",Sha256::digest(&data))};
                (StatusCode::PARTIAL_CONTENT,[("content-range",format!("bytes {start}-{end}/{}",f.size)),("etag",format!("\"playback-v1:{}\"","a".repeat(64))),("x-block-sha256",digest)],data).into_response()
            })).with_state(state.clone());
        let task = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let api = ApiClient::new(
            Endpoints::new(&format!("http://{address}/api/v1/"), true).unwrap(),
            Arc::new(MemoryVault::default()),
        )
        .unwrap();
        api.state.lock().await.token = Some("synthetic".into());
        (
            RamPlayback::start(api, state.id, "movie.mp4").unwrap(),
            state,
            task,
        )
    }
    #[test]
    fn decoder_range_selection_handles_seeks_suffixes_and_invalid_requests() {
        assert_eq!(selected_range(Some("bytes=75-"), 100), Some((75, 99, true)));
        assert_eq!(selected_range(Some("bytes=-12"), 100), Some((88, 99, true)));
        assert_eq!(selected_range(Some("bytes=1-6"), 100), Some((1, 6, true)));
        assert_eq!(selected_range(Some("bytes=100-"), 100), None);
        assert_eq!(selected_range(Some("bytes=1-2,5-6"), 100), None);
        assert_eq!(selected_range(Some("bytes=-0"), 100), None);
    }

    #[tokio::test]
    async fn ram_playback_starts_with_one_block_and_enforces_memory_pause_auth_and_cleanup() {
        let (stream, state, server) = fixture().await;
        let client = Client::builder().no_proxy().build().unwrap();
        assert!(is_ram_playback(&stream.url));
        // A saturated upload lane must not consume playback's reserved slots.
        let uploading = stream
            .source
            .api
            .file_requests
            .clone()
            .acquire_many_owned(2)
            .await
            .unwrap();
        let first = client
            .get(&stream.url)
            .header(header::RANGE, "bytes=0-127")
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        assert_eq!(&first[..], &[0; 128]);
        assert_eq!(state.reads.load(Ordering::Acquire), 1);
        drop(uploading);
        for n in 1..22 {
            let start = n * BLOCK;
            let data = client
                .get(&stream.url)
                .header(header::RANGE, format!("bytes={start}-{}", start + 15))
                .send()
                .await
                .unwrap()
                .bytes()
                .await
                .unwrap();
            assert_eq!(data[0], n as u8);
        }
        assert_eq!(stream.source.blocks.lock().await.len(), CACHE_BLOCKS);
        assert_eq!(
            stream
                .source
                .blocks
                .lock()
                .await
                .iter()
                .map(|(_, d)| d.len())
                .sum::<usize>(),
            16 * 1024 * 1024
        );
        stream.pause(true);
        let url = stream.url.clone();
        let reader = client.clone();
        let waiting = tokio::spawn(async move {
            reader
                .get(url)
                .header(
                    header::RANGE,
                    format!("bytes={}-{}", 24 * BLOCK, 24 * BLOCK + 15),
                )
                .send()
                .await
                .unwrap()
                .bytes()
                .await
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(state.reads.load(Ordering::Acquire), 22);
        stream.pause(false);
        assert_eq!(waiting.await.unwrap().unwrap()[0], 24);
        clear_playback_cache(&stream.url);
        tokio::time::timeout(Duration::from_secs(2), async {
            while !stream.source.blocks.lock().await.is_empty() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        stream.pause(false);
        state.allowed.store(false, Ordering::Release);
        let denied = client
            .get(&stream.url)
            .header(header::RANGE, "bytes=0-15")
            .send()
            .await;
        assert!(denied.is_err());
        let url = stream.url.clone();
        drop(stream);
        assert!(!is_ram_playback(&url));
        server.abort();
    }

    #[tokio::test]
    async fn poster_bounds_reads_without_interrupting_normal_playback() {
        let (stream, state, server) = fixture().await;
        let poster = RamPlayback::poster(stream.source.api.clone(), state.id, "movie.mp4").unwrap();
        let info = poster.source.metadata().await.unwrap();
        for index in [0, 31, 1, 2, 0] {
            poster.source.block(index * BLOCK, info).await.unwrap();
        }
        assert!(poster.source.block(3 * BLOCK, info).await.is_err());
        assert_eq!(state.reads.load(Ordering::Acquire), 4);
        drop(poster);
        let info = stream.source.metadata().await.unwrap();
        assert!(stream.source.block(3 * BLOCK, info).await.is_ok());
        server.abort();
    }

    #[tokio::test]
    async fn corrupt_playback_block_never_reaches_decoder_or_ram_cache() {
        let (stream, state, server) = fixture().await;
        state.corrupt.store(true, Ordering::Release);
        let result = Client::builder()
            .no_proxy()
            .build()
            .unwrap()
            .get(&stream.url)
            .header(header::RANGE, "bytes=0-15")
            .send()
            .await;
        if let Ok(response) = result {
            assert!(response.bytes().await.is_err());
        }
        assert!(stream.source.blocks.lock().await.is_empty());
        server.abort();
    }

    #[cfg(feature = "synthetic-media-tests")]
    #[tokio::test]
    async fn real_ffmpeg_reads_private_ram_source_without_preview_spool() {
        let root = tempfile::tempdir().unwrap();
        let movie = root.path().join("owned.mp4");
        let result = crate::process::command("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=64x48:rate=10",
                "-t",
                "1",
                "-c:v",
                "mpeg4",
                "-movflags",
                "+faststart",
            ])
            .arg(&movie)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let (stream, _, server) = fixture_data(std::fs::read(&movie).ok()).await;
        let url = stream.url.clone();
        let frame = tokio::task::spawn_blocking(move || {
            let mut cmd = crate::process::playback_command("ffmpeg", std::path::Path::new(&url));
            cmd.args([
                "-v",
                "error",
                "-i",
                &url,
                "-frames:v",
                "1",
                "-pix_fmt",
                "rgba",
                "-f",
                "rawvideo",
                "pipe:1",
            ]);
            crate::process::run_ram_preview(
                &mut cmd,
                Duration::from_secs(15),
                &AtomicBool::new(false),
                64 * 48 * 4,
            )
        })
        .await
        .unwrap()
        .unwrap();
        assert_eq!(frame.len(), 64 * 48 * 4);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
        drop(stream);
        server.abort();
    }
}
