import type { OrbitChatPlatformApi } from "../shared/ipc";

declare global {
  interface ImportMetaEnv {
    readonly MODE: string;
    readonly PROD: boolean;
    readonly VITE_API_BASE_URL?: string;
    readonly VITE_SERVICE_MODE?: string;
  }

  interface ImportMeta {
    readonly env: ImportMetaEnv;
  }

  interface Window {
    orbitChat?: OrbitChatPlatformApi;
  }
}

export {};
