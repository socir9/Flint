//! No host capture. Reports native runtime capabilities without opening a GUI.
fn main() {
    let runtime = livekit::rtc_engine::lk_runtime::LkRuntime::instance();
    let factory = runtime.pc_factory();
    let send = factory.get_rtp_sender_capabilities(libwebrtc::MediaType::Video);
    let receive = factory.get_rtp_receiver_capabilities(libwebrtc::MediaType::Video);
    for codec in screenshare::video_policy::Codec::ALL {
        println!(
            "{} send={} receive={}",
            codec.mime(),
            send.codecs
                .iter()
                .any(|c| c.mime_type.eq_ignore_ascii_case(codec.mime())),
            receive
                .codecs
                .iter()
                .any(|c| c.mime_type.eq_ignore_ascii_case(codec.mime()))
        );
    }
    println!(
        "Encoder backends: {:?}",
        libwebrtc::rtp_sender::VideoEncoderBackend::list_available()
            .into_iter()
            .collect::<Vec<_>>()
    );
}
