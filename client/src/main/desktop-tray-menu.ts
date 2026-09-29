import type { MenuItemConstructorOptions } from "electron";

export type DesktopPresence = "online" | "idle" | "dnd" | "invisible";

export type DesktopTrayAction =
  { type: "set-presence"; status: DesktopPresence } | { type: "toggle-microphone" };

export interface DesktopTrayState {
  authenticated: boolean;
  presence: DesktopPresence;
  callActive: boolean;
  microphoneEnabled: boolean;
  deafened: boolean;
}

export interface DesktopTrayActions {
  open(): void;
  dispatch(action: DesktopTrayAction): void;
  quit(): void;
}

const presenceOptions: Array<{ status: DesktopPresence; label: string }> = [
  { status: "online", label: "Online" },
  { status: "idle", label: "Idle" },
  { status: "dnd", label: "Do not disturb" },
  { status: "invisible", label: "Invisible" },
];

export function createDesktopTrayMenu(
  state: DesktopTrayState,
  actions: DesktopTrayActions,
): MenuItemConstructorOptions[] {
  return [
    { label: "Open OrbitChat", click: () => actions.open() },
    { type: "separator" },
    {
      label: "Presence",
      enabled: state.authenticated,
      submenu: presenceOptions.map(({ status, label }) => ({
        label,
        type: "radio" as const,
        checked: state.presence === status,
        click: () => actions.dispatch({ type: "set-presence", status }),
      })),
    },
    {
      label: state.deafened
        ? "Microphone disabled by deafen"
        : state.microphoneEnabled
          ? "Mute microphone"
          : "Unmute microphone",
      enabled: state.authenticated && state.callActive && !state.deafened,
      click: () => actions.dispatch({ type: "toggle-microphone" }),
    },
    { type: "separator" },
    { label: "Quit OrbitChat", click: () => actions.quit() },
  ];
}
