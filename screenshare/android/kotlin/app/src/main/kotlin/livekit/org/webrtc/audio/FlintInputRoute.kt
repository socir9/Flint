package livekit.org.webrtc.audio

// The pinned WebRTC module logs device.id on its public setter, even for
// null. The package-level recorder setter accepts null to restore OS routing
// for both the current AudioRecord and the next recording session.
internal fun JavaAudioDeviceModule.restoreSystemInput() {
    audioInput.setPreferredDevice(null)
}
