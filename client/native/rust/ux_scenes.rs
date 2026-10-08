//! Synthetic data for actual Slint screenshot acceptance, never normal startup.
use crate::{AttachmentRow, CallParticipantRow, MessageRow, NavRow, OrbitChat};
use slint::{Model, ModelRc, SharedString, VecModel};

fn picture(width: u32, height: u32) -> slint::Image {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let pixel = match (x < width / 2, y < height / 2) {
                (true, true) => [244, 74, 85, 255],
                (false, true) => [49, 190, 128, 255],
                (true, false) => [51, 114, 244, 255],
                (false, false) => [247, 193, 52, 255],
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(
        &rgba, width, height,
    ))
}

fn avatar_picture(width: u32, height: u32) -> slint::Image {
    let pixels = picture(width, height).to_rgba8().expect("RGBA fixture");
    orbitchat::avatar::as_image(width, height, pixels.as_bytes()).expect("valid avatar fixture")
}

pub fn apply(app: &OrbitChat, scene: &str) {
    if matches!(
        scene,
        "friends-search" | "friends-search-results" | "chat-composer" | "friends-call-compact"
    ) {
        app.set_authenticated(true);
        app.set_settings_open(false);
        app.set_error("".into());
        app.set_dialog_title("".into());
        if scene.starts_with("friends-search") {
            app.set_scope_id("".into());
            app.set_dialog_title("Add friend".into());
            app.set_dialog_kind("user-search".into());
            app.set_field_value(
                if scene.ends_with("results") {
                    "alex"
                } else {
                    ""
                }
                .into(),
            );
            app.set_friend_search_term(app.get_field_value());
            app.set_dialog_rows(if scene.ends_with("results") {
                ModelRc::new(VecModel::from(vec![NavRow {
                    id: "synthetic-user".into(),
                    title: "Alex Morgan".into(),
                    initials: "AM".into(),
                    ..Default::default()
                }]))
            } else {
                Default::default()
            });
        } else if scene == "chat-composer" {
            app.set_can_send(true);
            app.set_can_submit(true);
            app.set_draft("A composer with room for a thoughtful message.\nShift+Enter starts a new line.\nAttachments and emoji stay within reach.".into());
        } else {
            app.set_scope_id("".into());
            app.set_direct_call_active(true);
            app.set_direct_call_scope_id("synthetic-call-room".into());
            app.set_call_title("Alex Morgan".into());
            app.set_call_status("connected".into());
        }
        return;
    }
    if matches!(
        scene,
        "call-panel"
            | "call-failed"
            | "chat-attachments"
            | "chat-media-posters"
            | "chat-media-loading"
            | "chat-grouped"
            | "image-zoom"
    ) {
        app.set_dialog_title("".into());
        app.set_settings_open(false);
        app.set_authenticated(true);
        if scene.starts_with("call-") {
            app.set_direct_call_active(true);
            app.set_direct_call_scope_id(app.get_scope_id());
            app.set_call_title("Synthetic conversation".into());
            app.set_call_status(
                if scene == "call-failed" {
                    "idle"
                } else {
                    "connected"
                }
                .into(),
            );
            app.set_call_quality("Good".into());
            app.set_call_error(
                if scene == "call-failed" {
                    "Call signaling failed. Check your connection and retry the call."
                } else {
                    ""
                }
                .into(),
            );
            app.set_call_participants(ModelRc::new(VecModel::from(vec![
                CallParticipantRow {
                    name: "Alex Morgan".into(),
                    initials: "AM".into(),
                    local: true,
                    muted: false,
                    speaking: true,
                    ..Default::default()
                },
                CallParticipantRow {
                    name: "Jamie Rivera".into(),
                    initials: "JR".into(),
                    local: false,
                    muted: true,
                    speaking: false,
                    ..Default::default()
                },
            ])));
        } else if scene == "image-zoom" {
            app.set_media_open(true);
            app.set_media_inline(false);
            app.set_media_kind("image".into());
            app.set_media_status("Synthetic image · scroll to zoom".into());
            app.set_media_image(picture(320, 180));
        } else {
            let attachment = AttachmentRow {
                id: "synthetic-video".into(),
                filename: "Sample video.mp4".into(),
                content_type: "video/mp4".into(),
                kind: "video".into(),
                size: "2.4 MB".into(),
                poster: picture(320, 180),
                preview_state: "ready".into(),
                ..Default::default()
            };
            app.set_messages(ModelRc::new(VecModel::from(vec![
                MessageRow {
                    id: "synthetic-first".into(),
                    author: "Alex Morgan".into(),
                    initials: "AM".into(),
                    time: "12:30".into(),
                    content: "Messages from the same author stay together.".into(),
                    ..Default::default()
                },
                MessageRow {
                    id: "synthetic-second".into(),
                    author: "Alex Morgan".into(),
                    grouped: true,
                    content: "A follow-up without another profile header.".into(),
                    ..Default::default()
                },
                MessageRow {
                    id: "synthetic-third".into(),
                    author: "Alex Morgan".into(),
                    grouped: true,
                    content: "Video stays in this conversation.".into(),
                    attachments: ModelRc::new(VecModel::from(vec![attachment])),
                    ..Default::default()
                },
            ])));
            if scene == "chat-media-posters" || scene == "chat-media-loading" {
                let messages = app.get_messages();
                let mut last = messages.row_data(2).unwrap();
                let mut attachments: Vec<_> = last.attachments.iter().collect();
                attachments.push(AttachmentRow {
                    id: "synthetic-audio".into(),
                    filename: "Voice message.ogg".into(),
                    content_type: "audio/ogg".into(),
                    kind: "audio".into(),
                    size: "27 KB".into(),
                    ..Default::default()
                });
                last.attachments = ModelRc::new(VecModel::from(attachments));
                messages.set_row_data(2, last);
                app.set_media_open(false);
                if scene == "chat-media-loading" {
                    let row = messages.row_data(2).unwrap();
                    let mut video = row.attachments.row_data(0).unwrap();
                    video.preview_state = "loading".into();
                    video.preview_progress = 0.35;
                    video.preview_text = "Loading 1.4 / 4.0 MB".into();
                    video.poster = Default::default();
                    row.attachments.set_row_data(0, video);
                    messages.set_row_data(2, row);
                }
            }
            if scene == "chat-attachments" {
                app.set_media_open(true);
                app.set_media_inline(true);
                app.set_media_kind("video".into());
                app.set_media_attachment_id("synthetic-video".into());
                app.set_media_state("paused".into());
                app.set_media_image(picture(320, 180));
                app.set_media_duration(30000.);
                app.set_media_position(7000.);
            }
        }
        return;
    }

    match scene {
        "home-empty" => {
            app.set_scope_id("".into());
            app.set_server_id("".into());
            app.set_messages(Default::default());
            app.set_friends(Default::default());
            app.set_navigation(Default::default());
            app.set_servers(Default::default());
            app.set_members_open(false);
            app.set_home_title("Friends".into());
            app.set_conversation_title("Friends".into());
            app.set_username("Alex Morgan".into());
            app.set_user_initials("AM".into());
        }
        "login-register" => {
            app.set_register_mode(true);
        }
        "settings-about"
        | "settings-update-downloading"
        | "settings-update-preparing"
        | "settings-update-ready" => {
            app.set_settings_open(true);
            app.set_settings_section("about".into());
            app.set_dialog_title("".into());
            app.set_app_version(env!("CARGO_PKG_VERSION").into());
            app.set_update_progress_visible(scene != "settings-about");
            app.set_update_progress_indeterminate(scene == "settings-update-preparing");
            app.set_update_restart_ready(scene == "settings-update-ready");
            app.set_update_cancellable(scene == "settings-update-downloading");
            app.set_update_busy(matches!(
                scene,
                "settings-update-downloading" | "settings-update-preparing"
            ));
            let (status, button, progress, step) = match scene {
                "settings-update-downloading" => (
                    "Downloading the verified update package.",
                    "Downloading…",
                    0.42,
                    "42 MiB of 100 MiB",
                ),
                "settings-update-preparing" => (
                    "Preparing the update. You can keep using OrbitChat.",
                    "Preparing…",
                    0.0,
                    "Verifying files and preparing the update…",
                ),
                "settings-update-ready" => (
                    "Update prepared. Restart OrbitChat to finish installing.",
                    "Restart now",
                    1.0,
                    "Ready to restart",
                ),
                _ => ("OrbitChat is up to date.", "Check for updates", 0.0, ""),
            };
            app.set_update_status(status.into());
            app.set_update_button(button.into());
            app.set_update_progress(progress);
            app.set_update_progress_text(step.into());
        }
        "settings-voice"
        | "settings-screen"
        | "settings-connection"
        | "settings-appearance"
        | "settings-profile"
        | "settings-notifications" => {
            app.set_settings_open(true);
            app.set_settings_section(scene.trim_start_matches("settings-").into());
            app.set_dialog_title("".into());
            app.set_username("Alex Morgan".into());
            app.set_user_initials("AM".into());
            app.set_input_device_names(ModelRc::new(VecModel::from(vec![
                "System default".into(),
                "Studio microphone · USB".into(),
            ])));
            app.set_output_device_names(ModelRc::new(VecModel::from(vec![
                "System default".into(),
                "Headphones · USB".into(),
            ])));
            app.set_camera_device_names(ModelRc::new(VecModel::from(vec![
                "System default".into(),
                "HD webcam".into(),
            ])));
            app.set_input_device_index(1);
            app.set_output_device_index(1);
            app.set_camera_device_index(1);
            app.set_input_volume(0.8);
            app.set_output_volume(0.65);
            app.set_field_value("Alex Morgan".into());
            app.set_second_value("Building things and sharing ideas.".into());
        }
        "notifications" => {
            app.invoke_preference_open();
            app.invoke_preference_command("Notification rules".into());
        }
        "calls" => {
            app.set_call_status("connected".into());
            app.set_microphone_on(false);
            app.set_camera_on(true);
            app.set_ptt_enabled(true);
            app.set_local_video_visible(true);
            app.set_local_video_image(picture(640, 360));
            app.set_call_video_visible(true);
            app.set_call_video_image(picture(360, 640));
        }
        "emoji-picker" => app.invoke_open_emoji(),
        "thumbnail-loading" | "thumbnail-error" => {
            app.set_messages(ModelRc::new(VecModel::from(vec![MessageRow {
                id: "synthetic-private-image".into(),
                author: "Synthetic sender".into(),
                content: "Private image attachment".into(),
                time: "20:36".into(),
                thumbnail_key: "synthetic-image".into(),
                thumbnail_state: if scene.ends_with("error") {
                    "error"
                } else {
                    "loading"
                }
                .into(),
                ..Default::default()
            }])));
        }
        "avatars" | "images" | "emoji" => {
            let rows: Vec<_> = [(32, 128), (128, 32), (64, 64)]
                .into_iter()
                .enumerate()
                .map(|(index, (width, height))| MessageRow {
                    id: format!("ux-{index}").into(),
                    author: format!("Synthetic {width} × {height}").into(),
                    avatar: avatar_picture(width, height),
                    time: "20:36".into(),
                    content: if scene == "emoji" {
                        "Emoji: 😀 🐧 🎉 ❤️ 👍🏽 — Zażółć gęślą jaźń — 日本語".into()
                    } else {
                        "Aspect ratio and circular clipping fixture".into()
                    },
                    thumbnail: if scene == "images" {
                        picture(width, height)
                    } else {
                        Default::default()
                    },
                    thumbnail_key: if scene == "images" {
                        format!("synthetic-image-{index}").into()
                    } else {
                        Default::default()
                    },
                    ..Default::default()
                })
                .collect();
            app.set_messages(ModelRc::new(VecModel::from(rows)));
            app.set_user_avatar(avatar_picture(32, 128));
        }
        "profile" | "pins" => {
            if scene == "profile" {
                app.set_settings_open(true);
                app.set_settings_section("profile".into());
            }
            app.set_dialog_kind(scene.into());
            app.set_dialog_title(if scene == "profile" {
                "Profile — A deliberately long synthetic display name with Unicode Żółw".into()
            } else {
                "Pinned messages".into()
            });
            app.set_dialog_description(
                "Synthetic content for bounded modal layout and keyboard acceptance.".into(),
            );
            if scene == "profile" {
                app.set_field_label("Display name".into());
                app.set_field_value("Synthetic profile with a long display name".into());
                app.set_second_label("Bio".into());
                app.set_second_value("A synthetic profile, never a real account.".into());
                app.set_dialog_actions(ModelRc::new(VecModel::from(
                    [
                        "Avatar",
                        "Save profile",
                        "Sign out",
                        "Sign out all sessions",
                    ]
                    .map(SharedString::from)
                    .to_vec(),
                )));
            } else {
                app.set_dialog_rows(ModelRc::new(VecModel::from(
                    (0..12)
                        .map(|index| NavRow {
                            id: format!("pin-{index}").into(),
                            title: format!("Pinned message {index}: a long original message that remains reachable").into(),
                            subtitle: "Open this message in history".into(),
                            ..Default::default()
                        })
                        .collect::<Vec<_>>(),
                )));
            }
            app.invoke_focus_dialog();
        }
        value
            if value.starts_with("image")
                || value.starts_with("video")
                || matches!(value, "audio" | "media-loading" | "media-error") =>
        {
            let kind = if value.starts_with("image") {
                "image"
            } else if value.starts_with("video") {
                "video"
            } else {
                "audio"
            };
            let loading = value.ends_with("loading");
            let error = value.ends_with("error");
            let (width, height) = if value.ends_with("portrait") {
                (360, 640)
            } else if value.ends_with("square") {
                (360, 360)
            } else {
                (640, 320)
            };
            app.set_media_open(true);
            app.set_media_kind(kind.into());
            app.set_media_state(
                if loading {
                    "loading"
                } else if error {
                    "error"
                } else if kind == "image" {
                    "ready"
                } else {
                    "paused"
                }
                .into(),
            );
            app.set_media_error(
                if error {
                    "This file is unsupported or damaged. Choose another file."
                } else {
                    ""
                }
                .into(),
            );
            app.set_media_status(if loading || error {
                "Media preview".into()
            } else if kind == "audio" {
                "Synthetic voice note".into()
            } else {
                format!("{kind} preview — synthetic {width} × {height}").into()
            });
            if kind != "audio" && !loading && !error {
                app.set_media_image(picture(width, height));
            }
            if kind != "image" && !loading && !error {
                app.set_media_duration(180_000.);
                app.set_media_position(41_000.);
                app.set_media_volume(0.6);
            }
        }
        _ => {}
    }
}
