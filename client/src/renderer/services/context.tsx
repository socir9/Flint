import { createContext, useContext, type ReactNode } from "react";

import type { OrbitChatPlatformApi } from "../../shared/ipc";
import { DeterministicMockClient } from "./mock/DeterministicMockClient";
import { DeterministicCallAdapter } from "./mock/DeterministicCallAdapter";
import { BrowserMediaDevicesService } from "./livekit/BrowserMediaDevicesService";
import { LiveKitCallAdapter } from "./livekit/LiveKitCallAdapter";
import { platformApi } from "./platform";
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
  const mock = new DeterministicMockClient();
  const services = createMockServices(mock, new DeterministicCallAdapter(120));
  if (import.meta.env.VITE_MEDIA_ADAPTER !== "livekit") return services;
  return {
    ...services,
    calls: new LiveKitCallAdapter(services.mediaTokens, services.platform),
    mediaDevices: new BrowserMediaDevicesService(),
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
