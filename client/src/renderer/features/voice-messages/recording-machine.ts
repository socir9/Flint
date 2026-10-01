export type RecordingState =
  | { status: "idle" }
  | { status: "requesting-permission" }
  | { status: "recording"; elapsedMs: number; level: number; maximumMs: number }
  | { status: "preview"; durationMs: number; objectUrl: string; format: string }
  | { status: "uploading"; durationMs: number; objectUrl: string; format: string }
  | {
      status: "failed";
      message: string;
      retryable: boolean;
      preview?: Extract<RecordingState, { status: "preview" }>;
    };

export type RecordingAction =
  | { type: "request" }
  | { type: "permission-granted"; maximumMs: number }
  | { type: "permission-denied" }
  | { type: "fail"; message: string; retryable: boolean }
  | { type: "tick"; elapsedMs: number; level: number }
  | { type: "stop"; objectUrl: string; format: string }
  | { type: "cancel" }
  | { type: "send" }
  | { type: "upload-failed"; message: string }
  | { type: "retry" }
  | { type: "sent" };

export function recordingReducer(state: RecordingState, action: RecordingAction): RecordingState {
  switch (action.type) {
    case "request":
      return state.status === "idle" || (state.status === "failed" && !state.preview)
        ? { status: "requesting-permission" }
        : state;
    case "permission-granted":
      return state.status === "requesting-permission"
        ? { status: "recording", elapsedMs: 0, level: 0, maximumMs: action.maximumMs }
        : state;
    case "permission-denied":
      return { status: "failed", message: "Microphone permission was denied.", retryable: true };
    case "fail":
      return { status: "failed", message: action.message, retryable: action.retryable };
    case "tick":
      if (state.status !== "recording") return state;
      return {
        ...state,
        elapsedMs: Math.min(state.maximumMs, Math.max(state.elapsedMs, action.elapsedMs)),
        level: Math.min(1, Math.max(0, action.level)),
      };
    case "stop":
      return state.status === "recording"
        ? {
            status: "preview",
            durationMs: state.elapsedMs,
            objectUrl: action.objectUrl,
            format: action.format,
          }
        : state;
    case "cancel":
    case "sent":
      return { status: "idle" };
    case "send":
      return state.status === "preview" ? { ...state, status: "uploading" } : state;
    case "upload-failed":
      return state.status === "uploading"
        ? {
            status: "failed",
            message: action.message,
            retryable: true,
            preview: { ...state, status: "preview" },
          }
        : state;
    case "retry":
      return state.status === "failed" && state.preview
        ? { ...state.preview, status: "uploading" }
        : state;
  }
}

export function preferredRecordingMimeType(supported: (type: string) => boolean): string | null {
  return (
    ["audio/webm;codecs=opus", "audio/ogg;codecs=opus", "audio/webm", "audio/mp4"].find(
      supported,
    ) ?? null
  );
}
