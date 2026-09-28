import { Mic, Pause, Send, Trash2, X } from "lucide-react";
import { useEffect, useReducer, useRef } from "react";

import { useServices } from "../../services/context";
import { useWorkspace } from "../../state/workspace";
import { formatDuration } from "../../utils/format";
import {
  preferredRecordingMimeType,
  recordingReducer,
  type RecordingState,
} from "./recording-machine";

interface VoiceRecorderProps {
  scopeId: string;
  onClose: () => void;
}

export function VoiceRecorder({ scopeId, onClose }: VoiceRecorderProps) {
  const services = useServices();
  const { queueUpload, sendMessage } = useWorkspace();
  const [state, dispatch] = useReducer(recordingReducer, { status: "idle" });
  const startedAt = useRef(0);
  const timer = useRef<number | undefined>(undefined);
  const recorder = useRef<MediaRecorder | null>(null);
  const stream = useRef<MediaStream | null>(null);
  const chunks = useRef<Blob[]>([]);
  const previewAudio = useRef<HTMLAudioElement>(null);
  const previewUrl = useRef<string | null>(null);
  const recordedBlob = useRef<Blob | null>(null);
  const audioContext = useRef<AudioContext | null>(null);
  const analyser = useRef<AnalyserNode | null>(null);
  const audioSource = useRef<MediaStreamAudioSourceNode | null>(null);

  function cleanMedia() {
    if (timer.current !== undefined) window.clearInterval(timer.current);
    timer.current = undefined;
    stream.current?.getTracks().forEach((track) => track.stop());
    stream.current = null;
    recorder.current = null;
    audioSource.current?.disconnect();
    audioSource.current = null;
    analyser.current = null;
    if (audioContext.current) void audioContext.current.close();
    audioContext.current = null;
  }

  function inputLevel(): number {
    const meter = analyser.current;
    if (!meter) return 0;
    const data = new Float32Array(meter.fftSize);
    meter.getFloatTimeDomainData(data);
    const rms = Math.sqrt(data.reduce((sum, sample) => sum + sample * sample, 0) / data.length);
    return Math.min(1, rms * 4);
  }

  function releasePreview() {
    if (previewUrl.current?.startsWith("blob:")) URL.revokeObjectURL(previewUrl.current);
    previewUrl.current = null;
    recordedBlob.current = null;
  }

  useEffect(
    () => () => {
      cleanMedia();
      releasePreview();
    },
    [],
  );

  async function start() {
    dispatch({ type: "request" });
    try {
      const info = await services.platform.getAppInfo();
      const maximumMs = 5 * 60_000;
      dispatch({ type: "permission-granted", maximumMs });
      startedAt.current = Date.now();
      if (!info.testMode) {
        if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === "undefined")
          throw new Error("Voice recording is unavailable on this device.");
        const mediaStream = await navigator.mediaDevices.getUserMedia({
          audio: true,
          video: false,
        });
        stream.current = mediaStream;
        const context = new AudioContext();
        const source = context.createMediaStreamSource(mediaStream);
        const meter = context.createAnalyser();
        meter.fftSize = 256;
        source.connect(meter);
        audioContext.current = context;
        audioSource.current = source;
        analyser.current = meter;
        const format = preferredRecordingMimeType((type) => MediaRecorder.isTypeSupported(type));
        if (!format) throw new Error("No supported recording format was found.");
        const mediaRecorder = new MediaRecorder(mediaStream, { mimeType: format });
        chunks.current = [];
        mediaRecorder.ondataavailable = (event) => {
          if (event.data.size > 0) chunks.current.push(event.data);
        };
        recorder.current = mediaRecorder;
        mediaRecorder.start(250);
      }
      timer.current = window.setInterval(() => {
        const elapsedMs = Date.now() - startedAt.current;
        const level = info.testMode ? 0.28 + (Math.floor(elapsedMs / 250) % 7) / 12 : inputLevel();
        dispatch({ type: "tick", elapsedMs, level });
        if (elapsedMs >= maximumMs) stop();
      }, 100);
    } catch (error) {
      cleanMedia();
      if (error instanceof DOMException && error.name === "NotAllowedError")
        dispatch({ type: "permission-denied" });
      else
        dispatch({
          type: "fail",
          message:
            error instanceof Error
              ? error.message
              : "Voice recording is unavailable on this device.",
          retryable: true,
        });
    }
  }

  function stop() {
    if (timer.current !== undefined) window.clearInterval(timer.current);
    timer.current = undefined;
    const activeRecorder = recorder.current;
    if (!activeRecorder) {
      cleanMedia();
      recordedBlob.current = new Blob(["OrbitChat deterministic voice message"], {
        type: "audio/webm",
      });
      previewUrl.current = "data:audio/webm;base64,GkXfo0AgQoaBAULygQFC8oEE";
      dispatch({
        type: "stop",
        objectUrl: previewUrl.current,
        format: "audio/webm",
      });
      return;
    }
    activeRecorder.onstop = () => {
      const blob = new Blob(chunks.current, { type: activeRecorder.mimeType });
      const url = URL.createObjectURL(blob);
      recordedBlob.current = blob;
      previewUrl.current = url;
      cleanMedia();
      dispatch({ type: "stop", objectUrl: url, format: activeRecorder.mimeType });
    };
    activeRecorder.stop();
  }

  async function uploadAndSend(preview: Extract<RecordingState, { status: "preview" }>) {
    const attachment = await queueUpload({
      name: `voice-message-${Date.now()}.webm`,
      size: Math.max(1024, Math.round(preview.durationMs * 4)),
      contentType: preview.format.split(";")[0] ?? "audio/webm",
      purpose: "voice-message",
      targetId: scopeId,
      ...(recordedBlob.current
        ? { source: { kind: "blob" as const, blob: recordedBlob.current } }
        : {}),
    });
    if (!attachment) {
      dispatch({ type: "upload-failed", message: "The voice message could not be uploaded." });
      return;
    }
    const result = await sendMessage(scopeId, "Voice message", [attachment.id]);
    if (result !== "sent") {
      dispatch({
        type: "upload-failed",
        message:
          result === "slowmode"
            ? "Slowmode is active. Wait before sending this recording again."
            : "The voice message could not be sent.",
      });
      return;
    }
    releasePreview();
    dispatch({ type: "sent" });
    onClose();
  }

  async function send() {
    if (state.status !== "preview") return;
    const preview = state;
    dispatch({ type: "send" });
    await uploadAndSend(preview);
  }

  if (state.status === "idle") {
    return (
      <div className="voice-recorder voice-recorder--idle">
        <Mic size={18} />
        <span>Record a voice message?</span>
        <button
          className="button button--primary button--compact"
          onClick={() => void start()}
          type="button"
        >
          Start recording
        </button>
        <button className="icon-button" aria-label="Close recorder" onClick={onClose} type="button">
          <X size={17} />
        </button>
      </div>
    );
  }
  if (state.status === "requesting-permission")
    return (
      <div className="voice-recorder" role="status">
        Requesting microphone permission…
      </div>
    );
  if (state.status === "failed")
    return (
      <div className="voice-recorder voice-recorder--failed" role="alert">
        <span>{state.message}</span>
        {state.retryable && (
          <button
            className="button button--quiet button--compact"
            onClick={() => {
              if (state.preview) {
                dispatch({ type: "retry" });
                void uploadAndSend(state.preview);
              } else {
                void start();
              }
            }}
            type="button"
          >
            Try again
          </button>
        )}
        <button className="icon-button" aria-label="Close recorder" onClick={onClose} type="button">
          <X size={17} />
        </button>
      </div>
    );
  if (state.status === "recording") {
    return (
      <div className="voice-recorder voice-recorder--active">
        <span className="recording-dot" aria-hidden="true" />
        <strong>Recording</strong>
        <span
          aria-label={`Input level ${Math.round(state.level * 100)} percent`}
          className="input-meter"
        >
          <i style={{ width: `${Math.round(state.level * 100)}%` }} />
        </span>
        <time>{formatDuration(state.elapsedMs)}</time>
        <button
          className="icon-button"
          aria-label="Cancel recording"
          onClick={() => {
            cleanMedia();
            dispatch({ type: "cancel" });
            onClose();
          }}
          type="button"
        >
          <Trash2 size={17} />
        </button>
        <button className="button button--primary button--compact" onClick={stop} type="button">
          <Pause size={16} />
          Stop
        </button>
      </div>
    );
  }
  const preview = state.status === "uploading" ? state : state.status === "preview" ? state : null;
  if (!preview) return null;
  return (
    <div className="voice-recorder voice-recorder--preview">
      {/* User-created recordings have no transcript track until the backend adds that contract. */}
      {/* eslint-disable-next-line jsx-a11y/media-has-caption */}
      <audio
        aria-label="Voice message preview"
        controls
        preload="metadata"
        ref={previewAudio}
        src={preview.objectUrl}
      />
      <span className="waveform" aria-hidden="true">
        {[0.3, 0.7, 0.45, 0.9, 0.5, 0.72, 0.28, 0.8, 0.56, 0.4, 0.68].map((level, index) => (
          <i key={index} style={{ height: `${level * 100}%` }} />
        ))}
      </span>
      <time>{formatDuration(preview.durationMs)}</time>
      <label className="playback-speed">
        <span className="sr-only">Preview playback speed</span>
        <select
          aria-label="Preview playback speed"
          defaultValue="1"
          onChange={(event) => {
            if (previewAudio.current)
              previewAudio.current.playbackRate = Number(event.currentTarget.value);
          }}
        >
          <option value="0.75">0.75×</option>
          <option value="1">1×</option>
          <option value="1.25">1.25×</option>
          <option value="1.5">1.5×</option>
          <option value="2">2×</option>
        </select>
      </label>
      <button
        className="icon-button"
        aria-label="Discard recording"
        disabled={state.status === "uploading"}
        onClick={() => {
          releasePreview();
          dispatch({ type: "cancel" });
        }}
        type="button"
      >
        <Trash2 size={17} />
      </button>
      <button
        className="button button--primary button--compact"
        disabled={state.status === "uploading"}
        onClick={() => void send()}
        type="button"
      >
        <Send size={16} />
        {state.status === "uploading" ? "Sending…" : "Send"}
      </button>
    </div>
  );
}
