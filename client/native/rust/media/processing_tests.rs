use super::*;

fn noise(seed: &mut u32) -> i16 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    ((*seed % 6001) as i32 - 3000) as i16
}

#[test]
fn native_noise_suppression_attenuates_stationary_noise_and_can_be_disabled() {
    let mut enabled = CaptureProcessor::new(true, false);
    let mut bypass = CaptureProcessor::new(false, false);
    let mut seed = 0x1234_5678;
    let (mut filtered_energy, mut original_energy) = (0.0, 0.0);
    for frame in 0..500 {
        let pcm: Vec<_> = (0..FRAME_SAMPLES).map(|_| noise(&mut seed)).collect();
        let mut filtered = pcm.clone();
        let mut unchanged = pcm.clone();
        enabled.process_frame(&mut filtered).unwrap();
        bypass.process_frame(&mut unchanged).unwrap();
        assert_eq!(unchanged, pcm, "Off changed the local monitor samples");
        if frame >= 100 {
            filtered_energy += filtered.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
            original_energy += pcm.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        }
    }
    assert!(
        filtered_energy < original_energy * 0.5,
        "Actual WebRTC APM did not reduce noise by at least 3 dB: ratio {}",
        filtered_energy / original_energy
    );
    enabled.configure(false);
    let mut pcm = vec![321; FRAME_SAMPLES];
    enabled.process_frame(&mut pcm).unwrap();
    assert_eq!(pcm, vec![321; FRAME_SAMPLES]);
}

#[test]
fn monitor_packetization_preserves_samples_without_zero_padding_or_unbounded_tail() {
    let mut processor = CaptureProcessor::new(false, false);
    let original: Vec<_> = (0..FRAME_SAMPLES * 7 + 83)
        .map(|v| (v % 1200) as i16)
        .collect();
    let mut processed = Vec::new();
    for packet in original.chunks(127) {
        processed.extend(processor.process_samples(packet).unwrap());
        assert!(processor.pending.len() < FRAME_SAMPLES);
    }
    assert_eq!(processed, original[..FRAME_SAMPLES * 7]);
    assert_eq!(
        processor.pending.iter().copied().collect::<Vec<_>>(),
        original[FRAME_SAMPLES * 7..]
    );
    processor.configure(true);
    assert!(
        processor.pending.is_empty(),
        "Setting change retained old-mode partial PCM"
    );
    assert!(
        processor
            .process_samples(&vec![0; MAX_PACKET_SAMPLES + 1])
            .is_err()
    );
    assert!(processor.process_frame(&mut [0; 3]).is_err());
}

#[test]
fn variable_monitor_packets_have_contiguous_capture_pts_and_reset_on_gaps() {
    let mut stream = MonitorProcessor::new(false);
    let mut captured = 0u64;
    let mut next_output = 123_000_000;
    for _ in 0..35 {
        let capture_pts = 123_000_000 + captured * 1_000_000_000 / 48_000;
        if let Some(packet) = stream
            .process(&[19; 733], capture_pts, false, false)
            .unwrap()
        {
            assert_eq!(packet.pts_ns, next_output);
            assert_eq!(
                packet.duration_ns,
                packet.pcm.len() as u64 * 1_000_000_000 / 48_000
            );
            next_output += packet.duration_ns;
        }
        captured += 733;
    }
    let packet = stream
        .process(&[25; 480], 5_000_000_000, true, false)
        .unwrap()
        .unwrap();
    assert_eq!(packet.pts_ns, 5_000_000_000);
    assert!(packet.discontinuity);
    assert!(
        packet.pcm.iter().all(|v| *v == 25),
        "Old partial PCM survived discontinuity"
    );
}
