//! Synthetic data for actual Slint screenshot acceptance, never normal startup.
use crate::{MessageRow, NavRow, OrbitChat};
use slint::{ModelRc, SharedString, VecModel};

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
    match scene {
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
