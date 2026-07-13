import { createContext, useContext, type ReactNode } from "react";

import type { OrbitChatPlatformApi } from "../../shared/ipc";
import { platformApi } from "./platform";

export interface AppServices {
  platform: OrbitChatPlatformApi;
}

const ServicesContext = createContext<AppServices | null>(null);

export function createDefaultServices(): AppServices {
  return { platform: platformApi() };
}

export function ServiceProvider({ children, value }: { children: ReactNode; value: AppServices }) {
  return <ServicesContext.Provider value={value}>{children}</ServicesContext.Provider>;
}

export function useServices(): AppServices {
  const value = useContext(ServicesContext);
  if (!value) throw new Error("ServiceProvider is missing");
  return value;
}
