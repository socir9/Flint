//! Long transfers run independently of call/control commands. Their results
//! are fenced by account and player generation before changing presentation.
use super::*;

pub(super) struct Job<T> {
    task: tokio::task::JoinHandle<Result<T, String>>,
    cancel: CancellationToken,
    epoch: u64,
    stamp: u64,
}
impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        if !self.task.is_finished() {
            self.cancel.cancel();
            self.task.abort();
        }
    }
}
pub(super) struct Completion<T> {
    epoch: u64,
    stamp: u64,
    cancelled: bool,
    result: Result<T, String>,
}
pub(super) async fn finish<T>(job: &mut Option<Job<T>>) -> Completion<T> {
    match job.as_mut() {
        Some(job) => Completion {
            epoch: job.epoch,
            stamp: job.stamp,
            result: (&mut job.task)
                .await
                .unwrap_or_else(|_| Err("The file operation stopped unexpectedly".into())),
            cancelled: job.cancel.is_cancelled(),
        },
        None => std::future::pending().await,
    }
}
fn token(slot: &Arc<Mutex<CancellationToken>>) -> CancellationToken {
    let next = CancellationToken::new();
    if let Ok(mut old) = slot.lock() {
        old.cancel();
        *old = next.clone();
    }
    next
}
// Match the existing per-message attachment count, independently of byte size.
const MAX_QUEUED_UPLOADS: usize = 10;

pub(super) fn queue_upload(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    commands: &mpsc::Sender<Command>,
    selected: SelectedUpload,
) -> Result<(), String> {
    if state.pending_uploads.len() + usize::from(state.retry.is_some()) >= MAX_QUEUED_UPLOADS {
        return Err(
            "At most 10 files can be queued. Finish or cancel the current uploads first".into(),
        );
    }
    if state.retry.is_some() || state.upload_job.is_some() {
        // A failed front item remains in retry; later files wait until the user
        // retries it or explicitly cancels the batch. Preserve each destination.
        state.pending_uploads.push_back(selected);
        return if state.upload_job.is_none() {
            // The actor reopens its existing Retry/Cancel dialog for this
            // actionable error, including after the previous dialog was closed.
            Err(
                "An earlier file is waiting for retry. Retry or cancel the queued uploads first"
                    .into(),
            )
        } else {
            Ok(())
        };
    }
    state.retry = Some(selected);
    start_upload(state, weak, api, commands)
}

pub(super) fn start_upload(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    commands: &mpsc::Sender<Command>,
) -> Result<(), String> {
    if state.upload_job.is_some() {
        return Err("A file is already uploading; finish or cancel it first".into());
    }
    let selected = state.retry.clone().ok_or("No selected file to retry")?;
    let epoch = selected.epoch;
    let cancel = token(&state.upload_cancel);
    let operation = cancel.clone();
    let api = api.clone();
    let weak = weak.clone();
    let commands = commands.clone();
    state.upload_job = Some(Job {
        epoch,
        stamp: 0,
        cancel,
        task: tokio::spawn(async move {
            let session = api.cancel_token().await;
            tokio::select! {
                biased;
                _=operation.cancelled()=>Err("Upload cancelled".into()),
                _=session.cancelled()=>Err("Upload cancelled by account change".into()),
                result=upload_selected(selected,&weak,&api,&commands,operation.clone())=>result,
            }
        }),
    });
    Ok(())
}
pub(super) fn finish_upload(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    commands: &mpsc::Sender<Command>,
    done: Completion<()>,
) {
    if api.epoch() != done.epoch {
        return;
    }
    if done.cancelled {
        state.pending_uploads.clear();
    }
    if done.result.is_ok() || done.cancelled {
        state.retry = None;
        state.finalized = None;
        state.record_file = None;
        state.record_scope = None;
    }
    if done.result.is_ok() && !done.cancelled {
        while let Some(selected) = state.pending_uploads.pop_front() {
            if selected.epoch == api.epoch() {
                state.retry = Some(selected);
                // The finished job has been removed by the actor and the
                // selected file is present, so this cannot fail admission.
                if let Err(error) = start_upload(state, weak, api, commands) {
                    let _ = weak.upgrade_in_event_loop(move |app| app.set_error(error.into()));
                }
                break;
            }
        }
    }
    let current = api.clone();
    let retry = state.retry.is_some();
    let uploading = state.upload_job.is_some();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != done.epoch {
            return;
        }
        app.set_uploading(uploading);
        if let Err(error) = done.result {
            app.set_error(if done.cancelled {
                "Upload cancelled".into()
            } else {
                error.into()
            });
            if retry {
                crate::presentation::dialog(
                    &app,
                    Dialog {
                        title: "Upload interrupted".into(),
                        kind: "media-upload".into(),
                        description: "The selected file remains available for retry.".into(),
                        actions: vec!["Retry upload".into(), "Cancel upload".into()],
                        ..Default::default()
                    },
                );
            }
        }
    });
}

enum Body {
    Memory(Arc<Vec<u8>>),
    Disk(orbitchat::network::api::DownloadedFile),
}
pub(super) struct PreparedPreview {
    file: Option<tempfile::TempPath>,
    player: Option<Playback>,
    kind: String,
    title: String,
    inline: bool,
}
struct PreviewRequest {
    id: Uuid,
    mime: String,
    title: String,
    inline: bool,
    epoch: u64,
    stamp: u64,
    generation: Arc<AtomicU64>,
    assets: Option<crate::media_assets::MediaAssets>,
    synthetic: bool,
    output: Option<String>,
    volume: f64,
}
pub(super) fn start_preview(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    action: &str,
    id: &str,
    title: &str,
    epoch: u64,
) -> Result<(), String> {
    let mime = action.split_once(':').ok_or("Invalid attachment type")?.1;
    let id = id.parse::<Uuid>().map_err(|_| "Invalid attachment")?;
    if !(mime.starts_with("image/") || mime.starts_with("audio/") || mime.starts_with("video/")) {
        return start_download(state, weak, api, id, title, epoch);
    }
    state.preview_job.take();
    let stamp = state.player_generation.fetch_add(1, Ordering::SeqCst) + 1;
    state.player.take();
    state.file.take();
    state.player_error = None;
    state.transport_applied = state.transport_revision.load(Ordering::SeqCst);
    let cancel = token(&state.preview_cancel);
    let request = PreviewRequest {
        id,
        mime: mime.into(),
        title: title.into(),
        inline: action.starts_with("inline-attachment:"),
        epoch,
        stamp,
        generation: state.player_generation.clone(),
        assets: state.assets.clone(),
        synthetic: state.synthetic_output,
        output: state.preferences.output_device.clone(),
        volume: state.playback_volume.unwrap_or(1.),
    };
    let kind = if mime.starts_with("image/") {
        "image"
    } else if mime.starts_with("audio/") {
        "audio"
    } else {
        "video"
    };
    let current = api.clone();
    let generation = request.generation.clone();
    let title = request.title.clone();
    let inline = request.inline;
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != epoch || generation.load(Ordering::SeqCst) != stamp {
            return;
        }
        app.set_media_image(Default::default());
        app.set_media_position(0.);
        app.set_media_duration(0.);
        app.set_media_error("".into());
        app.set_media_load_progress(-1.);
        app.set_media_transport_intent("".into());
        app.set_media_load_text("Loading…".into());
        app.set_media_kind(kind.into());
        app.set_media_inline(inline);
        app.set_media_attachment_id(id.to_string().into());
        app.set_image_zoom(1.);
        app.set_media_status(title.into());
        app.set_media_state("loading".into());
        app.set_dialog_title("".into());
        app.set_media_open(true);
    });
    let api = api.clone();
    let weak = weak.clone();
    let operation = cancel.clone();
    state.preview_job = Some(Job {
        epoch,
        stamp,
        cancel,
        task: tokio::spawn(async move { prepare_preview(request, weak, api, operation).await }),
    });
    Ok(())
}

async fn prepare_preview(
    request: PreviewRequest,
    weak: slint::Weak<OrbitChat>,
    api: Arc<ApiClient>,
    cancel: CancellationToken,
) -> Result<PreparedPreview, String> {
    let started = std::time::Instant::now();
    let progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync> =
        if let Some(assets) = &request.assets {
            loading_progress(
                weak.clone(),
                api.clone(),
                assets.clone(),
                request.epoch,
                assets.generation(),
                None,
                request.generation.clone(),
            )
        } else {
            Arc::new(|_, _| {})
        };
    let cached = if let Some(assets) = &request.assets {
        match assets
            .load(
                request.id,
                crate::media_assets::Priority::Playback,
                cancel.clone(),
                progress.clone(),
            )
            .await
        {
            Ok(bytes) => Some(bytes),
            Err(error) if crate::media_assets::requires_disk(&error) => None,
            Err(error) => return Err(error),
        }
    } else {
        None
    };
    let body = match cached {
        Some(bytes) => Body::Memory(bytes),
        None => Body::Disk(
            api.download_verified_file(request.id, None, cancel.clone(), progress)
                .await
                .map_err(|e| e.message)?,
        ),
    };
    #[cfg(test)]
    timing_phase("verified_body");
    playback_timing("verified_body", started);
    let callback = frames(
        weak,
        api.clone(),
        request.epoch,
        request.generation.clone(),
        FrameTarget::Player,
    );
    tokio::task::spawn_blocking(move || {
        let valid = || {
            api.epoch() == request.epoch
                && !cancel.is_cancelled()
                && request.generation.load(Ordering::SeqCst) == request.stamp
        };
        if !valid() {
            return Err("The media operation was cancelled".into());
        }
        if request.mime.starts_with("image/") {
            let image = match body {
                Body::Memory(bytes) => decode_image(SharedBody(bytes), 1920, 1080)?,
                Body::Disk(file) => decode_image_reader(
                    std::io::BufReader::new(
                        file.file
                            .reopen()
                            .map_err(|_| "Private image staging failed")?,
                    ),
                    1920,
                    1080,
                )?,
            };
            if !valid() {
                return Err("The media operation was cancelled".into());
            }
            callback(image);
            return Ok(PreparedPreview {
                file: None,
                player: None,
                kind: "image".into(),
                title: request.title,
                inline: request.inline,
            });
        }
        let file = match body {
            Body::Disk(file) => file.file.into_temp_path(),
            Body::Memory(bytes) => {
                let file = tempfile::NamedTempFile::new()
                    .map_err(|_| "Private media staging failed")?
                    .into_temp_path();
                std::fs::write(&file, bytes.as_slice())
                    .map_err(|_| "Private media staging failed")?;
                file
            }
        };
        #[cfg(test)]
        timing_phase("staged_file");
        playback_timing("staged_file", started);
        if !valid() {
            return Err("The media operation was cancelled".into());
        }
        let player = Playback::open_with_output(
            &file,
            request.synthetic,
            request.output.as_deref(),
            callback,
        )?;
        #[cfg(test)]
        timing_phase("decoder_open");
        playback_timing("decoder_open", started);
        player.volume(request.volume);
        if !valid() {
            return Err("The media operation was cancelled".into());
        }
        if request.inline {
            player.play()?;
        }
        Ok(PreparedPreview {
            file: Some(file),
            player: Some(player),
            kind: if request.mime.starts_with("audio/") {
                "audio"
            } else {
                "video"
            }
            .into(),
            title: request.title,
            inline: request.inline,
        })
    })
    .await
    .map_err(|_| "Private media preparation failed")?
}

pub(super) fn finish_preview(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    done: Completion<PreparedPreview>,
) {
    if api.epoch() != done.epoch
        || state.player_generation.load(Ordering::SeqCst) != done.stamp
        || done.cancelled
    {
        return;
    }
    let current = api.clone();
    let generation = state.player_generation.clone();
    match done.result {
        Ok(prepared) => {
            state.player = prepared.player;
            state.file = prepared.file;
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != done.epoch || generation.load(Ordering::SeqCst) != done.stamp
                {
                    return;
                }
                app.set_media_status(prepared.title.into());
                app.set_media_state(
                    if prepared.kind == "image" {
                        "ready"
                    } else {
                        "starting"
                    }
                    .into(),
                );
                if prepared.kind != "image" {
                    app.set_media_load_text("Starting playback…".into());
                    app.set_media_load_progress(-1.);
                }
                if prepared.inline
                    && prepared.kind != "image"
                    && app.get_media_transport_intent().is_empty()
                {
                    app.set_media_transport_intent("playing".into());
                }
            });
        }
        Err(error) => {
            let _ = weak.upgrade_in_event_loop(move |app| {
                if current.epoch() != done.epoch || generation.load(Ordering::SeqCst) != done.stamp
                {
                    return;
                }
                app.set_media_state("error".into());
                app.set_media_transport_intent("".into());
                app.set_media_error(error.into());
            });
        }
    }
}

pub(super) enum DownloadOutcome {
    Saved,
    Cancelled,
}

pub(super) async fn save_verified_download(
    api: &ApiClient,
    id: Uuid,
    destination: std::path::PathBuf,
    epoch: u64,
    operation: CancellationToken,
    progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync>,
) -> Result<DownloadOutcome, String> {
    if api.epoch() != epoch || operation.is_cancelled() {
        return Err("Download cancelled".into());
    }
    let directory = destination.parent().ok_or("Invalid download destination")?;
    let file = api
        .download_verified_file(id, Some(directory), operation.clone(), progress)
        .await
        .map_err(|e| e.message)?;
    let api = api.clone();
    tokio::task::spawn_blocking(move || {
        if api.epoch() != epoch || operation.is_cancelled() {
            return Err("Download cancelled".into());
        }
        file.file
            .persist(destination)
            .map(|_| DownloadOutcome::Saved)
            .map_err(|_| "Could not save the verified file".to_string())
    })
    .await
    .map_err(|_| "Could not save the verified file")?
}

pub(super) fn start_download(
    state: &mut Session,
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    id: Uuid,
    title: &str,
    epoch: u64,
) -> Result<(), String> {
    if state.synthetic_output {
        return Err("Save dialogs are disabled in headless verification".into());
    }
    if state.download_job.is_some() {
        return Err("A file is already downloading; finish or cancel it first".into());
    }
    let cancel = token(&state.download_cancel);
    let operation = cancel.clone();
    let generation = state.download_generation.clone();
    let stamp = generation.fetch_add(1, Ordering::SeqCst) + 1;
    let api = api.clone();
    let weak = weak.clone();
    let title = title.to_owned();
    let current = api.clone();
    let label = title.clone();
    let start_generation = generation.clone();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() == epoch && start_generation.load(Ordering::SeqCst) == stamp {
            app.set_download_active(true);
            app.set_download_label(label.into());
            app.set_download_progress(0.);
            app.set_download_attachment_id(id.to_string().into());
            app.set_download_status("Choose where to save".into());
            app.set_download_error("".into());
        }
    });
    state.download_job = Some(Job {
        epoch,
        stamp,
        cancel,
        task: tokio::spawn(async move {
            let target = tokio::select! {_=operation.cancelled()=>return Err("Download cancelled".into()),target=rfd::AsyncFileDialog::new().set_file_name(&title).save_file()=>target};
            let Some(target) = target else {
                return Ok(DownloadOutcome::Cancelled);
            };
            if api.epoch() != epoch {
                return Err("Download cancelled by account change".into());
            }
            let destination = target.path().to_path_buf();
            let ui = weak.clone();
            let current = api.clone();
            let progress = Arc::new(move |bytes: u64, total: Option<u64>| {
                let current = current.clone();
                let generation = generation.clone();
                let value = (bytes as f64 / total.unwrap_or(1).max(1) as f64).clamp(0., 1.) as f32;
                let _ = ui.upgrade_in_event_loop(move |app| {
                    if current.epoch() == epoch && generation.load(Ordering::SeqCst) == stamp {
                        app.set_download_progress(value);
                        app.set_download_status("Downloading and verifying".into());
                    }
                });
            });
            save_verified_download(&api, id, destination, epoch, operation, progress).await
        }),
    });
    Ok(())
}
pub(super) fn finish_download(
    weak: &slint::Weak<OrbitChat>,
    api: &Arc<ApiClient>,
    generation: Arc<AtomicU64>,
    done: Completion<DownloadOutcome>,
) {
    let current = api.clone();
    let _ = weak.upgrade_in_event_loop(move |app| {
        if current.epoch() != done.epoch || generation.load(Ordering::SeqCst) != done.stamp {
            return;
        }
        app.set_download_active(false);
        match done.result {
            Ok(DownloadOutcome::Saved) => {
                app.set_download_status("Saved".into());
                app.set_download_progress(1.);
                app.set_download_error("".into());
            }
            Ok(DownloadOutcome::Cancelled) => {
                app.set_download_status("Cancelled".into());
                app.set_download_error("".into());
            }
            Err(_) if done.cancelled => {
                app.set_download_status("Cancelled".into());
                app.set_download_error("".into());
            }
            Err(error) => {
                app.set_download_status("Download failed".into());
                app.set_download_error(error.clone().into());
                app.set_error(error.into());
            }
        }
    });
}
