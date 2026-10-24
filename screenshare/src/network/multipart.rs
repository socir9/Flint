//! Protocol v2: a credential-free selection journal and bounded direct-to-S3 parts.
use super::*;
use std::path::{Path, PathBuf};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

#[derive(Deserialize)]
pub(super) struct MultipartStatus {
    pub upload: Upload,
    pub transfer_state: String,
    pub part_size: u64,
    pub part_count: u32,
    pub parts: Vec<StoredPart>,
    pub verified_bytes: u64,
    pub error_code: Option<String>,
}
#[derive(Deserialize)]
pub(super) struct StoredPart {
    number: u32,
    size: u64,
    etag: String,
}
#[derive(Deserialize)]
struct PartUrl {
    number: u32,
    url: String,
}
#[derive(Serialize, Deserialize)]
struct UploadJournal {
    version: u32,
    owner: Uuid,
    api: String,
    selection: Value,
    nonce: Uuid,
}

/// Journals contain identifiers and metadata only. Atomic private files avoid
/// torn writes; callers choose an account-specific directory. No bearer, cookie,
/// storage key, upload URL, or long-lived credential is serialized.
pub(super) fn save_private_json<T: Serialize>(path: &Path, value: &T) -> Result<(), ApiError> {
    use std::io::Write;
    let directory = path
        .parent()
        .ok_or_else(|| ApiError::local("file", "Invalid transfer directory"))?;
    std::fs::create_dir_all(directory)
        .map_err(|_| ApiError::local("file", "Could not create transfer directory"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))
            .map_err(|_| ApiError::local("file", "Could not protect transfer directory"))?;
    }
    let mut file = tempfile::NamedTempFile::new_in(directory)
        .map_err(|_| ApiError::local("file", "Could not create transfer journal"))?;
    let bytes = serde_json::to_vec(value)
        .map_err(|_| ApiError::local("file", "Could not encode transfer journal"))?;
    file.write_all(&bytes)
        .and_then(|_| file.as_file().sync_all())
        .map_err(|_| ApiError::local("file", "Could not save transfer journal"))?;
    file.persist(path)
        .map_err(|_| ApiError::local("file", "Could not commit transfer journal"))?;
    Ok(())
}

pub(super) fn selection_key(owner: Uuid, api: &str, selection: &Value) -> String {
    use sha2::{Digest, Sha256};
    let mut digest = Sha256::new();
    digest.update(owner.as_bytes());
    digest.update(api.as_bytes());
    digest.update(serde_json::to_vec(selection).expect("JSON value serializes"));
    format!("{:x}", digest.finalize())
}

fn read_journal(path: &Path) -> Result<Option<UploadJournal>, ApiError> {
    match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(metadata)
            if metadata.is_file()
                && !metadata.file_type().is_symlink()
                && metadata.len() <= 65536 =>
        {
            let bytes = std::fs::read(path)
                .map_err(|_| ApiError::local("file", "Could not read transfer journal"))?;
            serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(|_| ApiError::local("file", "Transfer journal is invalid"))
        }
        _ => Err(ApiError::local("file", "Unsafe transfer journal")),
    }
}

impl ApiClient {
    async fn transfer_request<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        cancel: &CancellationToken,
    ) -> Result<T, ApiError> {
        for retry in 0..6 {
            match self.request(method.clone(), path, body.clone(), None).await {
                Ok(value) => return Ok(value),
                Err(error)
                    if retry < 5
                        && (error.code == "network"
                            || matches!(error.status, 408 | 429 | 500 | 502 | 503 | 504)) =>
                {
                    tokio::select! {
                        _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                        _=tokio::time::sleep(Duration::from_secs(error.retry_after_seconds.unwrap_or(1 << retry).min(32)))=>{},
                    }
                }
                Err(error) => return Err(error),
            }
        }
        unreachable!("bounded retries return on their final iteration")
    }
    pub async fn cancel_upload_attempt(&self, attempt: &mut UploadAttempt) -> Result<(), ApiError> {
        let remote = attempt.multipart.take();
        attempt.multipart_nonce = None;
        attempt.binding = None;
        if let Some(path) = attempt.journal.take() {
            match tokio::fs::remove_file(path).await {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err(ApiError::local("file", "Could not remove transfer journal")),
            }
        }
        if let Some(id) = remote {
            let _: Value = self
                .mutate(Method::DELETE, &format!("uploads/{id}/multipart"), None)
                .await?;
        }
        Ok(())
    }

    async fn upload_part(
        &self,
        path: &Path,
        upload: Uuid,
        number: u32,
        offset: u64,
        length: u64,
        digest: Option<String>,
        mut signed: String,
        cancel: CancellationToken,
        progress: Arc<dyn Fn(u64) + Send + Sync>,
    ) -> Result<(), ApiError> {
        use base64::Engine;
        use futures_util::TryStreamExt;
        use md5::{Digest, Md5};
        let session = self.cancel_token().await;
        let content_md5 = if let Some(digest) = digest {
            digest
        } else {
            // Compatibility with a server negotiating a different part geometry.
            let mut file = tokio::fs::File::open(path)
                .await
                .map_err(|_| ApiError::local("file", "Selected file unavailable"))?;
            file.seek(std::io::SeekFrom::Start(offset))
                .await
                .map_err(|_| ApiError::local("file", "Could not seek file"))?;
            let mut hash = Md5::new();
            let mut remaining = length;
            let mut buffer = vec![0; 65536];
            while remaining > 0 {
                let capacity = remaining.min(buffer.len() as u64) as usize;
                let count = tokio::select! {
                    _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                    _=session.cancelled()=>return Err(ApiError::cancelled()),
                    count=file.read(&mut buffer[..capacity])=>count.map_err(|_|ApiError::local("file","Could not hash part"))?,
                };
                if count == 0 {
                    return Err(ApiError::local(
                        "upload_changed",
                        "Selected file is truncated",
                    ));
                }
                hash.update(&buffer[..count]);
                remaining -= count as u64;
            }
            base64::engine::general_purpose::STANDARD.encode(hash.finalize())
        };
        for retry in 0..6 {
            if retry > 0 {
                let urls: Vec<PartUrl> = self
                    .transfer_request(
                        Method::POST,
                        &format!("uploads/{upload}/multipart/parts"),
                        Some(json!({"numbers":[number],"retry_reason":"network"})),
                        &cancel,
                    )
                    .await?;
                signed = urls
                    .into_iter()
                    .find(|u| u.number == number)
                    .ok_or_else(|| ApiError::local("upload_protocol", "Missing signed part"))?
                    .url;
            }
            let url = Url::parse(&signed)
                .map_err(|_| ApiError::local("storage_origin", "Invalid storage URL"))?;
            if url.origin() != self.endpoints.storage_origin.origin()
                || !url.username().is_empty()
                || url.password().is_some()
                || url.fragment().is_some()
            {
                return Err(ApiError::local(
                    "storage_origin",
                    "Upload URL changed storage origin",
                ));
            }
            let mut file = tokio::fs::File::open(path)
                .await
                .map_err(|_| ApiError::local("file", "Selected file unavailable"))?;
            file.seek(std::io::SeekFrom::Start(offset))
                .await
                .map_err(|_| ApiError::local("file", "Could not seek file"))?;
            let slot = tokio::select! {
                _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                _=session.cancelled()=>return Err(ApiError::cancelled()),
                slot=self.file_requests.clone().acquire_owned()=>slot.map_err(|_|ApiError::cancelled())?,
            };
            let observing = progress.clone();
            let mut sent = 0;
            let (activity, idle) = tokio::sync::watch::channel(tokio::time::Instant::now());
            let stream = tokio_util::io::ReaderStream::with_capacity(file.take(length), 65536)
                .inspect_ok(move |bytes| {
                    sent += bytes.len() as u64;
                    activity.send_replace(tokio::time::Instant::now());
                    observing(sent);
                });
            let result = tokio::select! {
                _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                _=session.cancelled()=>return Err(ApiError::cancelled()),
                _=file_transfer::upload_idle(idle,Duration::from_secs(30))=>None,
                result=self.file_http.put(url).header(header::CONTENT_LENGTH,length).header("Content-MD5",&content_md5).body(reqwest::Body::wrap_stream(stream)).send()=>result.ok(),
            };
            drop(slot);
            if result
                .is_some_and(|r| r.status().is_success() && r.headers().contains_key(header::ETAG))
            {
                progress(length);
                return Ok(());
            }
            progress(0);
            if retry < 5 {
                tokio::select! {
                    _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                    _=session.cancelled()=>return Err(ApiError::cancelled()),
                    _=tokio::time::sleep(Duration::from_secs(1<<retry))=>{},
                }
            }
        }
        Err(ApiError::local(
            "upload_retry",
            "Retry to resume confirmed upload parts",
        ))
    }

    pub(super) async fn multipart_upload(
        &self,
        path: &Path,
        size: u64,
        mut body: Value,
        attempt: &mut UploadAttempt,
        cancel: CancellationToken,
        progress: Arc<dyn Fn(u64, u64) + Send + Sync>,
    ) -> Result<Upload, ApiError> {
        let owner: User = self.get("users/me").await?;
        let expected_checksum = body["checksum_sha256"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let key = selection_key(owner.id, self.endpoints.api.as_str(), &body);
        let journal_path: Option<PathBuf> = attempt
            .journal_directory
            .as_ref()
            .map(|d| d.join(format!("{key}.json")));
        let mut nonce = *attempt.multipart_nonce.get_or_insert_with(Uuid::new_v4);
        if let Some(ref journal) = journal_path {
            if let Some(saved) = read_journal(journal)? {
                if saved.version != 2
                    || saved.owner != owner.id
                    || saved.api != self.endpoints.api.as_str()
                    || saved.selection != body
                {
                    return Err(ApiError::local(
                        "upload_identity",
                        "Transfer belongs to another account, file or server",
                    ));
                }
                nonce = saved.nonce;
            } else {
                save_private_json(
                    journal,
                    &UploadJournal {
                        version: 2,
                        owner: owner.id,
                        api: self.endpoints.api.as_str().into(),
                        selection: body.clone(),
                        nonce,
                    },
                )?;
            }
        }
        attempt.journal = journal_path;
        attempt.multipart_nonce = Some(nonce);
        body["client_nonce"] = nonce.to_string().into();
        let mut status: MultipartStatus = if let Some(id) = attempt.multipart {
            self.transfer_request(
                Method::GET,
                &format!("uploads/{id}/multipart"),
                None,
                &cancel,
            )
            .await?
        } else {
            match self
                .transfer_request(Method::POST, "uploads/multipart", Some(body), &cancel)
                .await
            {
                Ok(status) => status,
                // Deployment compatibility: old servers advertise no protocol-v2 endpoint.
                Err(error) if matches!(error.status, 404 | 405) => {
                    return Err(ApiError::local(
                        "multipart_unsupported",
                        "This server needs the resumable-transfer update before large uploads",
                    ))
                }
                Err(error) => return Err(error),
            }
        };
        attempt.multipart = Some(status.upload.id);
        if status
            .upload
            .actual_size
            .is_some_and(|actual| actual != size)
            || status.part_size < 5 * 1024 * 1024
            || status.part_size > 5 * 1024 * 1024 * 1024
            || status.part_count == 0
            || status.part_count > 10000
            || status.part_count as u64 != size.div_ceil(status.part_size)
        {
            return Err(ApiError::local(
                "upload_protocol",
                "Invalid multipart geometry",
            ));
        }
        if status.transfer_state == "uploading" {
            // Two bounded streams share the global file budget. Sign a batch while
            // the preceding batch is idle; retries renew only their own part URL.
            let mut confirmed = 0u64;
            let mut missing = Vec::new();
            for number in 1..=status.part_count {
                let offset = (number as u64 - 1) * status.part_size;
                let length = status.part_size.min(size - offset);
                if status
                    .parts
                    .iter()
                    .any(|p| p.number == number && p.size == length && !p.etag.is_empty())
                {
                    confirmed += length;
                } else {
                    missing.push(number);
                }
            }
            progress(confirmed, size);
            let counters = Arc::new(std::sync::Mutex::new((
                confirmed,
                HashMap::<u32, u64>::new(),
                Instant::now(),
            )));
            for batch in missing.chunks(2) {
                let urls: Vec<PartUrl> = self
                    .transfer_request(
                        Method::POST,
                        &format!("uploads/{}/multipart/parts", status.upload.id),
                        Some(json!({"numbers":batch})),
                        &cancel,
                    )
                    .await?;
                if urls.len() != batch.len()
                    || batch
                        .iter()
                        .any(|number| urls.iter().filter(|u| u.number == *number).count() != 1)
                {
                    return Err(ApiError::local(
                        "upload_protocol",
                        "Invalid signed part batch",
                    ));
                }
                let mut pending = futures_util::stream::FuturesUnordered::new();
                for number in batch {
                    let number = *number;
                    let offset = (number as u64 - 1) * status.part_size;
                    let length = status.part_size.min(size - offset);
                    let signed = urls
                        .iter()
                        .find(|u| u.number == number)
                        .unwrap()
                        .url
                        .clone();
                    let digest = attempt
                        .part_digests
                        .as_ref()
                        .filter(|(geometry, _)| *geometry == status.part_size)
                        .and_then(|(_, digests)| digests.get(number as usize - 1))
                        .cloned();
                    let counters = counters.clone();
                    let progress = progress.clone();
                    let observing: Arc<dyn Fn(u64) + Send + Sync> = Arc::new(move |sent| {
                        let mut current = counters.lock().unwrap();
                        let previous = current.1.insert(number, sent).unwrap_or(0);
                        current.0 = current.0 - previous + sent;
                        if current.2.elapsed() >= Duration::from_millis(80) || sent == length {
                            progress(current.0, size);
                            current.2 = Instant::now();
                        }
                    });
                    pending.push(self.upload_part(
                        path,
                        status.upload.id,
                        number,
                        offset,
                        length,
                        digest,
                        signed,
                        cancel.clone(),
                        observing,
                    ));
                }
                while let Some(result) = pending.next().await {
                    result?;
                }
            }
            status = self
                .transfer_request(
                    Method::POST,
                    &format!("uploads/{}/multipart/finalize", status.upload.id),
                    None,
                    &cancel,
                )
                .await?;
        }
        loop {
            match status.transfer_state.as_str() {
                "ready" => {
                    if status.upload.actual_size != Some(size)
                        || status.upload.checksum_sha256.as_deref()
                            != Some(expected_checksum.as_str())
                    {
                        return Err(ApiError::local(
                            "upload_integrity",
                            "Final upload identity differs from selection",
                        ));
                    }
                    if let Some(ref journal) = attempt.journal {
                        let _ = tokio::fs::remove_file(journal).await;
                    }
                    return Ok(status.upload);
                }
                "failed" | "cancelled" => {
                    return Err(ApiError::local(
                        "upload_failed",
                        status
                            .error_code
                            .as_deref()
                            .unwrap_or("Transfer failed or cancelled"),
                    ))
                }
                "verifying" => progress(status.verified_bytes, 0), // total=0 means verification phase
                _ => {
                    return Err(ApiError::local(
                        "upload_protocol",
                        "Unexpected transfer state",
                    ))
                }
            }
            // No five-minute or total-duration deadline; polling is authenticated/refreshable.
            tokio::select! {
                _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                _=tokio::time::sleep(Duration::from_secs(2))=>{},
            }
            status = self
                .transfer_request(
                    Method::GET,
                    &format!("uploads/{}/multipart", status.upload.id),
                    None,
                    &cancel,
                )
                .await?;
        }
    }
}
