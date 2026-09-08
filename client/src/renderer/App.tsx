import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { lazy, Suspense, useState, type ReactNode } from "react";
import { HashRouter } from "react-router-dom";

import { ErrorBoundary } from "./app/ErrorBoundary";
import { StartupView } from "./app/StartupView";
import { ThemeBridge } from "./app/ThemeBridge";
import { OverlayProvider } from "./components/Overlay";
import { LiveAnnouncer } from "./components/LiveAnnouncer";
import { ServiceProvider, createDefaultServices, type AppServices } from "./services/context";
import { WorkspaceProvider } from "./state/workspace";

const ApplicationRoutes = lazy(() => import("./app/ApplicationRoutes"));

export interface AppProps {
  services?: AppServices;
  children?: ReactNode;
}

export function App({ services, children }: AppProps) {
  const [serviceValue] = useState(() => services ?? createDefaultServices());
  const [queryClient] = useState(
    () =>
      new QueryClient({
        defaultOptions: {
          queries: { retry: 1, staleTime: 15_000, refetchOnWindowFocus: false },
          mutations: { retry: false },
        },
      }),
  );

  return (
    <ErrorBoundary>
      <QueryClientProvider client={queryClient}>
        <ServiceProvider value={serviceValue}>
          <WorkspaceProvider>
            <HashRouter>
              <OverlayProvider>
                <ThemeBridge />
                <a className="skip-link" href="#main-content">
                  Skip to conversation
                </a>
                <LiveAnnouncer />
                {children ?? (
                  <Suspense fallback={<StartupView message="Preparing your workspace…" />}>
                    <ApplicationRoutes />
                  </Suspense>
                )}
              </OverlayProvider>
            </HashRouter>
          </WorkspaceProvider>
        </ServiceProvider>
      </QueryClientProvider>
    </ErrorBoundary>
  );
}
