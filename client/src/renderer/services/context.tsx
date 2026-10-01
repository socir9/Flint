import { createContext, useContext, type ReactNode } from "react";

import { resolveApiBaseUrl, resolveMediaOrigins } from "../../shared/api-endpoint";
import type { OrbitChatPlatformApi } from "../../shared/ipc";
import { DeterministicMockClient } from "./mock/DeterministicMockClient";
import { DeterministicCallAdapter } from "./mock/DeterministicCallAdapter";
import { BrowserMediaDevicesService } from "./livekit/BrowserMediaDevicesService";
import { LiveKitCallAdapter } from "./livekit/LiveKitCallAdapter";
import { ApiClient } from "./api/ApiClient";
import { platformApi } from "./platform";
import { RealtimeClient } from "./realtime/RealtimeClient";
import { resolveServiceMode } from "./service-mode";
import type {
  AuthenticationService,
  CallService,
  ChannelsService,
  ConversationsService,
  FriendsService,
  MediaDevicesService,
  MediaTokensService,
  MessagesService,
  RealtimeService,
  RolesService,
  ScenarioControls,
  ServersService,
  UploadsService,
  UsersService,
} from "./ports";

export interface AppServices {
  platform: OrbitChatPlatformApi;
  auth: AuthenticationService;
  users: UsersService;
  friends: FriendsService;
  conversations: ConversationsService;
  servers: ServersService;
  roles: RolesService;
  channels: ChannelsService;
  messages: MessagesService;
  uploads: UploadsService;
  mediaTokens: MediaTokensService;
  mediaDevices: MediaDevicesService;
  realtime: RealtimeService;
  calls: CallService;
  scenario?: ScenarioControls;
}

const ServicesContext = createContext<AppServices | null>(null);

export function createDefaultServices(): AppServices {
  if (
    resolveServiceMode({
      MODE: import.meta.env.MODE,
      PROD: import.meta.env.PROD,
      VITE_SERVICE_MODE: import.meta.env.VITE_SERVICE_MODE ?? "",
    }) === "mock"
  ) {
    const mock = new DeterministicMockClient();
    return createMockServices(mock, new DeterministicCallAdapter(120));
  }
  const platform = platformApi();
  const api = new ApiClient({
    baseUrl: resolveApiBaseUrl(import.meta.env.MODE, import.meta.env.VITE_API_BASE_URL),
    platform,
  });
  const realtime = new RealtimeClient({
    url: api.realtimeUrl(),
    token: () => api.realtimeToken(),
    targetKind: (scopeId) => api.realtimeTargetKind(scopeId),
    normalizeEvent: (event) => api.normalizeRealtimeEvent(event),
  });
  const mediaDevices = new BrowserMediaDevicesService();
  return {
    platform,
    auth: api,
    users: api,
    friends: api,
    conversations: api,
    servers: api,
    roles: api,
    channels: api,
    messages: api,
    uploads: api,
    mediaTokens: api,
    realtime,
    mediaDevices,
    calls: new LiveKitCallAdapter(
      api,
      platform,
      undefined,
      resolveMediaOrigins(
        import.meta.env.MODE,
        import.meta.env.VITE_API_BASE_URL,
        import.meta.env.VITE_PUBLIC_CONNECT_ORIGINS_JSON,
      ),
      mediaDevices,
    ),
  };
}

export function createMockServices(
  mock = new DeterministicMockClient({ latencyMs: 0 }),
  calls = new DeterministicCallAdapter(),
): AppServices {
  return {
    platform: platformApi(),
    auth: mock,
    users: mock,
    friends: mock,
    conversations: mock,
    servers: mock,
    roles: mock,
    channels: mock,
    messages: mock,
    uploads: mock,
    mediaTokens: mock,
    mediaDevices: mock,
    realtime: mock,
    calls,
    scenario: mock,
  };
}

export function ServiceProvider({ children, value }: { children: ReactNode; value: AppServices }) {
  return <ServicesContext.Provider value={value}>{children}</ServicesContext.Provider>;
}

export function useServices(): AppServices {
  const value = useContext(ServicesContext);
  if (!value) throw new Error("ServiceProvider is missing");
  return value;
}
