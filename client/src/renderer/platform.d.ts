import type { OrbitChatPlatformApi } from "../shared/ipc";

declare global {
  interface Window {
    orbitChat?: OrbitChatPlatformApi;
  }
}

export {};
