use super::file_transfer::AuthenticatedResponse;
use super::multipart::{save_private_json, selection_key};
use super::*;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    owner: Uuid,
    api: String,
    upload: Uuid,
    size: u64,
    checksum: String,
    committed: u64,
}

impl ApiClient {
    /// Explicit opt-in for persisted private partial downloads, including small
    /// files. Ready files are returned only after fresh auth and full SHA-256.
    pub async fn download_resumable_file(
        &self,
        id: Uuid,
        directory: &Path,
        cancel: CancellationToken,
        progress: DownloadCallback,
    ) -> Result<DownloadedFile, ApiError> {
        let epoch = self.operation_epoch()?;
        let api = self.scoped(epoch);
        let session = api.cancel_token().await;
        let work = async {
            let upload: Upload = api.get(&format!("uploads/{id}")).await?;
            let size = upload
                .actual_size
                .ok_or_else(|| ApiError::local("media_size", "Missing verified size"))?;
            let checksum = upload
                .checksum_sha256
                .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                .ok_or_else(|| ApiError::local("media_checksum", "Missing verified checksum"))?;
            if upload.id != id || upload.state != "ready" {
                return Err(ApiError::local("media_identity", "File is unavailable"));
            }
            api.resumable_download(
                id,
                directory,
                size,
                &checksum.to_ascii_lowercase(),
                epoch,
                cancel.clone(),
                progress,
            )
            .await
        };
        tokio::select! {
            _=cancel.cancelled()=>Err(ApiError::cancelled()),
            _=session.cancelled()=>Err(ApiError::cancelled()),
            result=work=>result,
        }
    }

    pub(super) async fn resumable_download(
        &self,
        id: Uuid,
        directory: &Path,
        size: u64,
        checksum: &str,
        epoch: u64,
        cancel: CancellationToken,
        progress: DownloadCallback,
    ) -> Result<DownloadedFile, ApiError> {
        use sha2::{Digest, Sha256};
        let owner: User = self.get("users/me").await?;
        let key = selection_key(
            owner.id,
            self.endpoints.api.as_str(),
            &json!({"id":id,"size":size,"sha256":checksum}),
        );
        let journal = directory.join(format!(".download-{key}.json"));
        let partial = directory.join(format!(".download-{key}.part"));
        let lock_path = directory.join(format!(".download-{key}.lock"));
        let mut checkpoint = Checkpoint {
            owner: owner.id,
            api: self.endpoints.api.as_str().into(),
            upload: id,
            size,
            checksum: checksum.into(),
            committed: 0,
        };
        tokio::fs::create_dir_all(directory)
            .await
            .map_err(|_| ApiError::local("file", "Could not prepare download directory"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))
                .map_err(|_| ApiError::local("file", "Could not protect download directory"))?;
        }
        for path in [&partial, &journal, &lock_path] {
            if let Ok(meta) = std::fs::symlink_metadata(path) {
                if !meta.is_file() || meta.file_type().is_symlink() {
                    return Err(ApiError::local("file", "Unsafe partial download path"));
                }
            }
        }
        let mut lock_options = std::fs::OpenOptions::new();
        lock_options
            .read(true)
            .write(true)
            .create(true)
            .truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            lock_options.mode(0o600);
        }
        let lock = lock_options
            .open(&lock_path)
            .map_err(|_| ApiError::local("file", "Could not lock partial download"))?;
        lock.try_lock().map_err(|_| {
            ApiError::local("download_busy", "This partial download is already in use")
        })?;
        if let Ok(meta) = std::fs::metadata(&journal) {
            if meta.len() > 65536 {
                return Err(ApiError::local("file", "Invalid download checkpoint"));
            }
            let saved: Checkpoint = serde_json::from_slice(
                &std::fs::read(&journal)
                    .map_err(|_| ApiError::local("file", "Could not read checkpoint"))?,
            )
            .map_err(|_| ApiError::local("file", "Invalid download checkpoint"))?;
            if saved.owner != owner.id
                || saved.api != checkpoint.api
                || saved.upload != id
                || saved.size != size
                || saved.checksum != checksum
                || saved.committed > size
            {
                return Err(ApiError::local(
                    "media_identity",
                    "Partial download identity changed",
                ));
            }
            checkpoint = saved;
        }
        let mut options = std::fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options
            .open(&partial)
            .map_err(|_| ApiError::local("file", "Could not open private partial file"))?;
        if file
            .metadata()
            .map_err(|_| ApiError::local("file", "Could not inspect partial file"))?
            .len()
            < checkpoint.committed
        {
            checkpoint.committed = 0;
        }
        file.set_len(checkpoint.committed)
            .map_err(|_| ApiError::local("file", "Could not restore committed download"))?;
        let mut writer = tokio::fs::File::from_std(file);
        let mut hash = Sha256::new();
        let mut buffer = vec![0; 65536];
        let mut left = checkpoint.committed;
        while left > 0 {
            let capacity = left.min(buffer.len() as u64) as usize;
            let count = tokio::select! {
                _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                result=writer.read(&mut buffer[..capacity])=>result.map_err(|_|ApiError::local("file","Could not read partial file"))?,
            };
            if count == 0 {
                return Err(ApiError::local(
                    "media_integrity",
                    "Partial file is truncated",
                ));
            }
            hash.update(&buffer[..count]);
            left -= count as u64;
        }
        save_private_json(&journal, &checkpoint)?;
        let mut received = checkpoint.committed;
        let mut failures = 0u32;
        let path = format!("uploads/{id}/content");
        let validator = format!("\"sha256:{checksum}\"");
        progress(received, Some(size));
        while received < size {
            let previous = self
                .state
                .lock()
                .await
                .token
                .as_ref()
                .map(|t| t.expose_secret().to_owned());
            let result = self
                .open_response_range(
                    Method::GET,
                    &path,
                    None,
                    None,
                    epoch,
                    true,
                    if received > 0 {
                        Some((received, &validator))
                    } else {
                        None
                    },
                )
                .await;
            let AuthenticatedResponse {
                response,
                cancel: session,
                _permit,
            } = match result {
                Ok(response) => response,
                Err(error) if error.code == "network" && failures < 5 => {
                    failures += 1;
                    tokio::time::sleep(Duration::from_secs(1 << failures)).await;
                    continue;
                }
                Err(error) => return Err(error),
            };
            if response.status() == StatusCode::UNAUTHORIZED && failures < 5 {
                drop(response);
                drop(_permit);
                self.refresh(epoch, previous).await?;
                failures += 1;
                continue;
            }
            if !response.status().is_success() {
                return Err(ApiError::local(
                    "download_http",
                    "Download authorization/storage failed",
                ));
            }
            if received > 0 && response.status() == StatusCode::OK {
                // Old server/changed validator ignored Range: safely restart the private file.
                writer
                    .set_len(0)
                    .await
                    .map_err(|_| ApiError::local("file", "Could not restart partial download"))?;
                writer
                    .seek(std::io::SeekFrom::Start(0))
                    .await
                    .map_err(|_| ApiError::local("file", "Could not restart download"))?;
                received = 0;
                hash = Sha256::new();
                checkpoint.committed = 0;
                save_private_json(&journal, &checkpoint)?;
            }
            let expected_range = format!("bytes {received}-{}/{size}", size - 1);
            if (response.status() == StatusCode::PARTIAL_CONTENT
                && response
                    .headers()
                    .get(header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    != Some(expected_range.as_str()))
                || (response.status() != StatusCode::PARTIAL_CONTENT
                    && response.status() != StatusCode::OK)
                || response
                    .content_length()
                    .is_some_and(|length| length != size - received)
                || (received == 0
                    && response.status() == StatusCode::OK
                    && response.headers().contains_key(header::CONTENT_RANGE))
            {
                return Err(ApiError::local(
                    "media_range",
                    "Download range/size did not match requested object",
                ));
            }
            let mut stream = response.bytes_stream();
            let mut interrupted = false;
            let mut last_progress = Instant::now();
            let mut last_checkpoint = Instant::now();
            loop {
                let chunk = tokio::select! {
                    _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                    _=session.cancelled()=>return Err(ApiError::cancelled()),
                    _=tokio::time::sleep(Duration::from_secs(5).saturating_sub(last_checkpoint.elapsed())), if received>checkpoint.committed => {
                        writer.sync_all().await.map_err(|_|ApiError::local("file","Could not commit partial download"))?;
                        checkpoint.committed=received;
                        save_private_json(&journal,&checkpoint)?;
                        progress(received,Some(size));
                        last_checkpoint=Instant::now();
                        continue;
                    },
                    result=tokio::time::timeout(Duration::from_secs(30),stream.next())=>result,
                };
                match chunk {
                    Ok(Some(Ok(bytes))) => {
                        received = received
                            .checked_add(bytes.len() as u64)
                            .filter(|n| *n <= size)
                            .ok_or_else(|| {
                                ApiError::local("media_size", "Download exceeds verified size")
                            })?;
                        writer.write_all(&bytes).await.map_err(|_| {
                            ApiError::local(
                                "file",
                                "Could not save partial download; check disk space",
                            )
                        })?;
                        hash.update(&bytes);
                        if received - checkpoint.committed >= 64 * 1024 * 1024
                            || last_checkpoint.elapsed() >= Duration::from_secs(5)
                        {
                            writer.sync_all().await.map_err(|_| {
                                ApiError::local("file", "Could not commit partial download")
                            })?;
                            checkpoint.committed = received;
                            save_private_json(&journal, &checkpoint)?;
                            last_checkpoint = Instant::now();
                            progress(received, Some(size));
                        }
                        if last_progress.elapsed() >= Duration::from_millis(80) {
                            progress(received, Some(size));
                            last_progress = Instant::now();
                        }
                    }
                    Ok(None) => break,
                    _ => {
                        interrupted = true;
                        break;
                    }
                }
            }
            writer
                .sync_all()
                .await
                .map_err(|_| ApiError::local("file", "Could not commit partial download"))?;
            checkpoint.committed = received;
            save_private_json(&journal, &checkpoint)?;
            drop(_permit);
            if interrupted || received < size {
                if failures >= 5 {
                    return Err(ApiError::local(
                        "network",
                        "Download interrupted; retry to resume saved bytes",
                    ));
                }
                failures += 1;
                tokio::select! {
                    _=cancel.cancelled()=>return Err(ApiError::cancelled()),
                    _=tokio::time::sleep(Duration::from_secs(1 << failures))=>{},
                }
            }
        }
        if format!("{:x}", hash.finalize()) != checksum {
            writer.set_len(0).await.map_err(|_| {
                ApiError::local("file", "Could not discard corrupted partial download")
            })?;
            checkpoint.committed = 0;
            save_private_json(&journal, &checkpoint)?;
            return Err(ApiError::local(
                "media_integrity",
                "Downloaded file failed SHA-256 verification",
            ));
        }
        let current: Upload = self.get(&format!("uploads/{id}")).await?;
        if current.id != id
            || current.state != "ready"
            || current.actual_size != Some(size)
            || current.checksum_sha256.as_deref() != Some(checksum)
            || self.epoch() != epoch
            || cancel.is_cancelled()
        {
            return Err(ApiError::cancelled());
        }
        writer
            .sync_all()
            .await
            .map_err(|_| ApiError::local("file", "Could not finish verified download"))?;
        drop(writer);
        // Detach READY bytes from the deterministic resume path while its lock
        // is still held. A new download must never truncate a returned file.
        let temporary = tempfile::Builder::new()
            .prefix("verified-download-")
            .suffix(&file_transfer::preview_suffix(&current.filename))
            .tempfile_in(directory)
            .map_err(|_| ApiError::local("file", "Could not prepare verified download"))?
            .into_temp_path();
        tokio::fs::rename(&partial, &temporary)
            .await
            .map_err(|_| ApiError::local("file", "Could not finalize verified download"))?;
        let verified = std::fs::File::open(&temporary)
            .map_err(|_| ApiError::local("file", "Could not open verified download"))?;
        let file = tempfile::NamedTempFile::from_parts(verified, temporary);
        let _ = tokio::fs::remove_file(&journal).await;
        progress(received, Some(size));
        Ok(DownloadedFile {
            file,
            bytes: received,
        })
    }
}
