//! File bodies are verified on disk; the preview cache keeps its RAM budget.
use super::*;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub struct DownloadedFile {
    pub file: tempfile::NamedTempFile,
    pub bytes: u64,
}

pub(super) struct AuthenticatedResponse {
    pub response: reqwest::Response,
    pub cancel: CancellationToken,
    pub _permit: tokio::sync::OwnedSemaphorePermit,
}

pub(super) fn preview_suffix(filename: &str) -> String {
    let extension = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if [
        "png", "jpg", "jpeg", "webp", "gif", "bmp", "avif", "mp4", "webm", "mkv", "mov", "avi",
        "m4v", "m4b", "mka", "weba", "aif", "aiff", "amr", "mpeg", "mpg", "mpe", "m2v", "mts", "m2ts", "ts", "ogv", "flv", "wmv", "asf", "3gp",
        "3g2", "vob", "f4v", "mp3", "wav", "ogg", "oga", "flac", "m4a", "aac", "opus",
    ]
    .contains(&extension.as_str())
    {
        format!(".{extension}")
    } else {
        ".bin".into()
    }
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn sha256_etag(value: &header::HeaderValue) -> Option<&str> {
    let value = value.to_str().ok()?.strip_prefix("\"sha256:")?.strip_suffix('"')?;
    valid_sha256(value).then_some(value)
}

impl ApiClient {
    /// Retain an outgoing media preview only when it matches the completed
    /// upload's server-confirmed size and checksum. The selected file may have
    /// changed during upload; in that case the caller uses a verified download.
    pub async fn cache_uploaded_preview(
        &self,
        source: &Path,
        upload: &crate::network::models::Upload,
        directory: &Path,
        cancel: CancellationToken,
    ) -> Result<tempfile::NamedTempFile, ApiError> {
        use sha2::{Digest, Sha256};
        let epoch = self.operation_epoch()?;
        let session = self.cancel_token().await;
        let expected = upload
            .actual_size
            .ok_or_else(|| ApiError::local("media_integrity", "Upload size unavailable"))?;
        if expected > 64 * 1024 * 1024 {
            return Err(ApiError::local("preview_size", "Large originals are saved on request without copying into preview cache"));
        }
        let checksum = upload
            .checksum_sha256
            .as_deref()
            .ok_or_else(|| ApiError::local("media_integrity", "Upload checksum unavailable"))?;
        tokio::fs::create_dir_all(directory)
            .await
            .map_err(|_| ApiError::local("file", "Could not prepare preview cache"))?;
        let file = tempfile::Builder::new()
            .prefix("upload-preview-")
            .suffix(&preview_suffix(&upload.filename))
            .tempfile_in(directory)
            .map_err(|_| ApiError::local("file", "Could not create preview cache"))?;
        let mut writer = tokio::fs::File::from_std(
            file.reopen()
                .map_err(|_| ApiError::local("file", "Could not open preview cache"))?,
        );
        let mut reader = tokio::fs::File::open(source)
            .await
            .map_err(|_| ApiError::local("file", "Selected file unavailable"))?;
        let mut hash = Sha256::new();
        let mut received = 0u64;
        let mut buffer = vec![0; 65536];
        loop {
            let count = tokio::select! {
                _ = cancel.cancelled() => return Err(ApiError::cancelled()),
                _ = session.cancelled() => return Err(ApiError::cancelled()),
                result = reader.read(&mut buffer) => result.map_err(|_| ApiError::local("file", "Could not read preview source"))?,
            };
            if count == 0 {
                break;
            }
            received += count as u64;
            if received > expected {
                return Err(ApiError::local("media_integrity", "Selected file changed"));
            }
            hash.update(&buffer[..count]);
            writer
                .write_all(&buffer[..count])
                .await
                .map_err(|_| ApiError::local("file", "Could not store preview"))?;
        }
        if received != expected || format!("{:x}", hash.finalize()) != checksum {
            return Err(ApiError::local("media_integrity", "Selected file changed"));
        }
        writer
            .flush()
            .await
            .map_err(|_| ApiError::local("file", "Could not finish preview"))?;
        if self.epoch() != epoch || cancel.is_cancelled() || session.is_cancelled() {
            return Err(ApiError::cancelled());
        }
        Ok(file)
    }
    /// Authorize fresh metadata, receive the exact body into a private file,
    /// and expose it only after size and SHA256 verification. No per-file byte
    /// ceiling; RAM stays bounded by the transport chunk rather than file size.
    /// `directory` permits an atomic final save on the chosen filesystem.
    pub async fn download_verified_file(
        &self,
        id: Uuid,
        directory: Option<&Path>,
        cancel: CancellationToken,
        progress: DownloadCallback,
    ) -> Result<DownloadedFile, ApiError> {
        self.download_verified_file_inner(id, directory, cancel, progress, None).await
    }

    /// Cache an attachment using its authenticated message size and the file response's
    /// SHA-256 validator. Older servers can supply the checksum through upload metadata.
    pub async fn cache_chat_attachment(
        &self,
        attachment: &Attachment,
        directory: Option<&Path>,
        cancel: CancellationToken,
    ) -> Result<DownloadedFile, ApiError> {
        self.download_verified_file_inner(
            attachment.upload_id, directory, cancel, Arc::new(|_, _| {}), Some(attachment),
        ).await
    }

    async fn verified_upload(&self, id: Uuid, epoch: u64) -> Result<(u64, String, String), ApiError> {
        let upload: Upload = self.get(&format!("uploads/{id}")).await?;
        if upload.id != id || upload.state != "ready" || self.epoch() != epoch {
            return Err(ApiError::local(
                "media_identity",
                "The file is no longer ready or its identity changed",
            ));
        }
        let expected = upload.actual_size.ok_or_else(|| {
            ApiError::local("media_size", "The server returned an invalid file size")
        })?;
        let checksum = upload.checksum_sha256.as_deref().filter(|value| valid_sha256(value))
            .ok_or_else(|| ApiError::local("media_checksum", "The server returned an invalid file checksum"))?
            .to_ascii_lowercase();
        Ok((expected, checksum, preview_suffix(&upload.filename)))
    }

    async fn download_verified_file_inner(
        &self,
        id: Uuid,
        directory: Option<&Path>,
        cancel: CancellationToken,
        progress: DownloadCallback,
        attachment: Option<&Attachment>,
    ) -> Result<DownloadedFile, ApiError> {
        let epoch = self.operation_epoch()?;
        let api = self.scoped(epoch);
        let session = api.cancel_token().await;
        tokio::select! {
            biased;
            _=cancel.cancelled()=>Err(ApiError::cancelled()),
            _=session.cancelled()=>Err(ApiError::cancelled()),
            result=api.verified_file(id,directory,epoch,cancel.clone(),progress,attachment)=>result,
        }
    }

    async fn verified_file(
        &self,
        id: Uuid,
        directory: Option<&Path>,
        epoch: u64,
        cancel: CancellationToken,
        progress: DownloadCallback,
        attachment: Option<&Attachment>,
    ) -> Result<DownloadedFile, ApiError> {
        use sha2::{Digest, Sha256};
        let fast_attachment = attachment.filter(|file| file.size <= 64 * 1024 * 1024);
        let metadata = if fast_attachment.is_none() {
            Some(self.verified_upload(id, epoch).await?)
        } else {
            None
        };
        if let (Some(directory), Some((expected, checksum, _))) = (directory, &metadata) {
            if *expected > 64 * 1024 * 1024 {
                return self.resumable_download(id, directory, *expected, checksum, epoch, cancel, progress).await;
            }
        }
        let path = format!("uploads/{id}/content");
        for attempt in 0..2 {
            let previous = self
                .state
                .lock()
                .await
                .token
                .as_ref()
                .map(|token| token.expose_secret().to_owned());
            let AuthenticatedResponse {
                response,
                cancel: session,
                _permit,
            } = self
                .open_response(Method::GET, &path, None, None, epoch, true)
                .await?;
            let status = response.status();
            if !status.is_success() {
                let error = read_error(response, &path).await?;
                // Refresh itself needs a request slot. Never retain all file
                // permits while concurrent 401s wait for the refresh gate.
                drop(_permit);
                if status == StatusCode::UNAUTHORIZED && attempt == 0 {
                    self.refresh(epoch, previous).await?;
                    continue;
                }
                return Err(error);
            }
            let (expected, checksum, suffix) = if let Some(metadata) = &metadata {
                metadata.clone()
            } else {
                let attachment = fast_attachment.expect("fast attachment or upload metadata");
                let checksum = match response.headers().get(header::ETAG).and_then(sha256_etag) {
                    Some(checksum) => checksum.to_ascii_lowercase(),
                    None => {
                        let (size, checksum, _) = self.verified_upload(id, epoch).await?;
                        if size != attachment.size {
                            return Err(ApiError::local("media_size", "The attachment size changed"));
                        }
                        checksum
                    }
                };
                (attachment.size, checksum, preview_suffix(&attachment.filename))
            };
            if status != StatusCode::OK
                || response.headers().contains_key(header::CONTENT_RANGE)
                || response
                    .content_length()
                    .is_some_and(|size| size != expected)
            {
                return Err(ApiError::local(
                    "media_size",
                    "The downloaded file does not match its verified size",
                ));
            }
            let mut builder = tempfile::Builder::new();
            builder.prefix(".screenshare-").suffix(&suffix);
            let file = match directory {
                Some(directory) => builder.tempfile_in(directory),
                None => builder.tempfile(),
            }
            .map_err(|_| {
                ApiError::local(
                    "file",
                    "Could not create a private download file; check free disk space",
                )
            })?;
            let mut writer = tokio::fs::File::from_std(file.reopen().map_err(|_| {
                ApiError::local("file", "Could not open the private download file")
            })?);
            let mut stream = response.bytes_stream();
            let mut received = 0u64;
            let mut hash = Sha256::new();
            let mut last_progress = Instant::now();
            progress(0, Some(expected));
            loop {
                let chunk = tokio::select! {
                    biased;
                    _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                    _=session.cancelled()=>return Err(ApiError::cancelled()),
                    chunk=tokio::time::timeout(Duration::from_secs(30),stream.next())=>chunk
                        .map_err(|_|ApiError::local("download_stalled", "The download stopped making progress"))?,
                };
                let Some(chunk) = chunk else { break };
                let chunk = chunk
                    .map_err(|_| ApiError::local("network", "The download was interrupted"))?;
                received = received
                    .checked_add(chunk.len() as u64)
                    .filter(|size| *size <= expected)
                    .ok_or_else(|| {
                        ApiError::local(
                            "media_size",
                            "The downloaded file exceeds its verified size",
                        )
                    })?;
                if self.epoch() != epoch {
                    return Err(ApiError::cancelled());
                }
                writer.write_all(&chunk).await.map_err(|_| {
                    ApiError::local(
                        "file",
                        "Could not write the download; check free disk space",
                    )
                })?;
                hash.update(&chunk);
                if last_progress.elapsed() >= Duration::from_millis(80) {
                    progress(received, Some(expected));
                    last_progress = Instant::now();
                }
            }
            if received != expected || format!("{:x}", hash.finalize()) != checksum {
                return Err(ApiError::local(
                    "media_integrity",
                    "The downloaded file failed size or checksum verification",
                ));
            }
            writer
                .flush()
                .await
                .map_err(|_| ApiError::local("file", "Could not finish the download"))?;
            // Chat cache files are disposable. The Save action syncs its own staged copy.
            if attachment.is_none() {
                writer
                    .sync_all()
                    .await
                    .map_err(|_| ApiError::local("file", "Could not save the verified download"))?;
            }
            drop(writer);
            if self.epoch() != epoch || cancel.is_cancelled() || session.is_cancelled() {
                return Err(ApiError::cancelled());
            }
            progress(received, Some(expected));
            return Ok(DownloadedFile {
                file,
                bytes: received,
            });
        }
        Err(ApiError::local(
            "unauthenticated",
            "Sign in again to download this file",
        ))
    }

    pub(super) async fn open_response(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        nonce: Option<Uuid>,
        epoch: u64,
        file_transfer: bool,
    ) -> Result<AuthenticatedResponse, ApiError> {
        self.open_response_range(method, path, body, nonce, epoch, file_transfer, None).await
    }

    pub(super) async fn open_response_range(
        &self, method: Method, path: &str, body: Option<Value>, nonce: Option<Uuid>,
        epoch: u64, file_transfer: bool, range: Option<(u64, &str)>,
    ) -> Result<AuthenticatedResponse, ApiError> {
        self.open_response_slice(method, path, body, nonce, epoch, file_transfer,
            range.map(|(start, validator)| (start, None, validator))).await
    }

    pub(super) async fn open_response_slice(
        &self, method: Method, path: &str, body: Option<Value>, nonce: Option<Uuid>,
        epoch: u64, file_transfer: bool, range: Option<(u64, Option<u64>, &str)>,
    ) -> Result<AuthenticatedResponse, ApiError> {
        if path.starts_with('/') || path.contains("..") || path.contains('#') {
            return Err(ApiError::local("endpoint", "Invalid API path"));
        }
        let url = self
            .endpoints
            .api
            .join(path)
            .map_err(|_| ApiError::local("endpoint", "Invalid API path"))?;
        if url.origin() != self.endpoints.api.origin() {
            return Err(ApiError::local("endpoint", "API request changed origin"));
        }
        let state = self.state.lock().await;
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        let cancel = state.cancel.clone();
        let jar = state.jar.clone();
        let client = if file_transfer {
            &self.file_http
        } else {
            &self.http
        };
        let mut request = client
            .request(method, url.clone())
            .header(header::ORIGIN, "orbitchat://app");
        if let Some((offset, end, validator)) = range {
            request = request.header(header::RANGE,format!("bytes={offset}-{}", end.map(|n| n.to_string()).unwrap_or_default()))
                .header(header::IF_RANGE,validator);
        }
        if let Some(token) = &state.token {
            request = request.bearer_auth(token.expose_secret())
        }
        if let Some(cookies) = jar.cookies(&url) {
            request = request.header(header::COOKIE, cookies)
        }
        if let Some(nonce) = nonce {
            request = request.header("Idempotency-Key", nonce.to_string())
        }
        drop(state);
        if let Some(body) = body {
            request = request.json(&body)
        }
        // Full file bodies cannot exhaust the slots needed by text commands.
        let permits = if path.contains("/playback/") {
            &self.playback_requests
        } else if file_transfer {
            &self.file_requests
        } else {
            &self.requests
        };
        let _permit = tokio::select! {_=cancel.cancelled()=>return Err(ApiError::cancelled()),permit=permits.clone().acquire_owned()=>permit.map_err(|_|ApiError::cancelled())?};
        let deadline = Duration::from_secs(
            if path.starts_with("uploads/") && path.ends_with("/complete") {
                300
            } else {
                30
            },
        );
        let response = tokio::select! {
            _=cancel.cancelled()=>return Err(ApiError::cancelled()),
            result=tokio::time::timeout(deadline,request.send())=>result
                .map_err(|_|ApiError::local("network", "The server did not respond in time"))?
                .map_err(|_|ApiError::local("network", "Could not reach the server; check the address and connection"))?,
        };
        if epoch != self.epoch() {
            return Err(ApiError::cancelled());
        }
        if !response.status().is_success() {
            use crate::diagnostics::{self, Value as LogValue};
            let route = if path == "media/token" {
                "media_token"
            } else if path.starts_with("uploads/") {
                "upload"
            } else if path.starts_with("friends/") {
                "friend_request"
            } else {
                "api"
            };
            let mut fields = vec![
                ("route", LogValue::Code(route)),
                (
                    "http_status",
                    LogValue::Count(response.status().as_u16() as u64),
                ),
            ];
            if let Some(id) = response
                .headers()
                .get("x-request-id")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| Uuid::parse_str(value).ok())
            {
                fields.push(("request_id", LogValue::Correlation(id)));
            }
            diagnostics::record("api_request_failed", &fields);
        }
        let cookies: Vec<String> = response
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok().map(str::to_owned))
            .collect();
        if !cookies.is_empty() {
            let mut state = self.state.lock().await;
            if epoch != self.epoch() {
                return Err(ApiError::cancelled());
            }
            for cookie in cookies {
                let name = cookie.split('=').next().unwrap_or_default();
                if ["orbitchat_refresh", "__Host-orbitchat_refresh"].contains(&name) {
                    state.jar.add_cookie_str(&cookie, &url);
                    if cookie.to_ascii_lowercase().contains("max-age=0") {
                        state.cookies.remove(name);
                    } else {
                        state.cookies.insert(name.into(), cookie);
                    }
                }
            }
        }
        Ok(AuthenticatedResponse {
            response,
            cancel,
            _permit,
        })
    }
}

async fn read_error(response: reqwest::Response, path: &str) -> Result<ApiError, ApiError> {
    let status = response.status();
    let mut stream = response.bytes_stream();
    let read = async {
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk
                .map_err(|_| ApiError::local("network", "The server response was interrupted"))?;
            if bytes.len().saturating_add(chunk.len()) > JSON_LIMIT {
                return Err(ApiError::local(
                    "size",
                    "The server error response is too large",
                ));
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(response_error(status, path, &bytes))
    };
    tokio::time::timeout(Duration::from_secs(30), read)
        .await
        .map_err(|_| ApiError::local("network", "The server did not finish its response"))?
}

pub(super) async fn upload_idle(
    mut activity: tokio::sync::watch::Receiver<tokio::time::Instant>,
    timeout: Duration,
) {
    loop {
        let deadline = *activity.borrow_and_update() + timeout;
        tokio::select! {
            biased;
            changed=activity.changed()=>if changed.is_err() {
                tokio::time::sleep_until(deadline).await;
                return;
            },
            _=tokio::time::sleep_until(deadline)=>return,
        }
    }
}

pub(super) fn transfer_error(path: &str, code: &str) -> Option<&'static str> {
    if !path.starts_with("uploads/") {
        return None;
    }
    match code {
        "upload_too_large" => Some("This server has a configured file size limit"),
        "storage_quota_exceeded" | "quota_exceeded" => {
            Some("The storage quota on this server has been reached")
        }
        "scanner_limit_exceeded" => {
            Some("The server's safety scanner cannot inspect this file size")
        }
        "scanner_unavailable" => {
            Some("The server's safety scanner is unavailable; this upload can be retried")
        }
        "storage_unavailable" => Some("File storage is temporarily unavailable; try again later"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_cache_preserves_media_extensions_and_bounds_unknown_suffixes() {
        for (name, expected) in [
            ("clip.WEBM", ".webm"),
            ("photo.GIF", ".gif"),
            ("sound.flac", ".flac"),
            ("photo.avif", ".avif"),
            ("video.mkv", ".mkv"),
            ("run.ps1", ".bin"),
            ("no-extension", ".bin"),
        ] {
            assert_eq!(preview_suffix(name), expected);
        }
    }
    #[tokio::test]
    async fn upload_progress_extends_idle_deadline_past_the_total_interval() {
        let (sender, receiver) = tokio::sync::watch::channel(tokio::time::Instant::now());
        let deadline = Duration::from_millis(180);
        let mut waiting = tokio::spawn(upload_idle(receiver, deadline));
        for _ in 0..8 {
            tokio::time::sleep(Duration::from_millis(40)).await;
            sender.send_replace(tokio::time::Instant::now());
            assert!(
                !waiting.is_finished(),
                "Active transfer was treated as a total-duration timeout"
            );
        }
        drop(sender);
        assert!(
            tokio::time::timeout(Duration::from_millis(35), &mut waiting)
                .await
                .is_err()
        );
        tokio::time::timeout(Duration::from_secs(2), waiting)
            .await
            .unwrap()
            .unwrap();
    }
}
