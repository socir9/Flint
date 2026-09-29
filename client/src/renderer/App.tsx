import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { lazy, Suspense, useEffect, useState, type ReactNode } from "react";
import { HashRouter } from "react-router-dom";

import type { DesktopPresence } from "../shared/ipc";
import { ErrorBoundary } from "./app/ErrorBoundary";
import { StartupView } from "./app/StartupView";
import { ThemeBridge } from "./app/ThemeBridge";
import { OverlayProvider } from "./components/Overlay";
import { LiveAnnouncer } from "./components/LiveAnnouncer";
import { ServiceProvider, createDefaultServices, type AppServices } from "./services/context";
import { useServices } from "./services/context";
import { WorkspaceProvider } from "./state/workspace";
import { useWorkspace } from "./state/workspace";

const ApplicationRoutes = lazy(() => import("./app/ApplicationRoutes"));

function desktopPresence(status: string | undefined): DesktopPresence {
  if (status === "idle") return "idle";
  if (status === "busy") return "dnd";
  if (status === "offline") return "invisible";
  return "online";
}

function DesktopStateBridge() {
  const services = useServices();
  const { calls, platform, realtime } = services;
  const { state } = useWorkspace();
  const authenticated = state.authStatus === "ready" && state.session !== null;
  const sessionUserId = state.session?.user.id;
  const profileStatus = state.session?.user.status;
  const [presenceOverride, setPresenceOverride] = useState<{
    sessionUserId: string | undefined;
    profileStatus: string | undefined;
    presence: DesktopPresence;
  } | null>(null);
  const presence =
    presenceOverride !== null &&
    presenceOverride.sessionUserId === sessionUserId &&
    presenceOverride.profileStatus === profileStatus
      ? presenceOverride.presence
      : desktopPresence(profileStatus);

  useEffect(() => {
    const publish = (snapshot: ReturnType<typeof calls.getSnapshot>) => {
      void platform
        .setDesktopState({
          authenticated,
          presence,
          callActive: authenticated && snapshot.status === "connected",
          microphoneEnabled:
            authenticated && snapshot.status === "connected" && snapshot.microphoneEnabled,
          deafened: authenticated && snapshot.status === "connected" && snapshot.deafened,
        })
        .catch(() => undefined);
    };
    return calls.subscribe(publish);
  }, [authenticated, calls, platform, presence]);

  useEffect(
    () =>
      platform.onDesktopAction((action) => {
        if (action.type === "release-push-to-talk") {
          void calls
            .setPushToTalk(false)
            .then(async () => {
              await platform.acknowledgePushToTalkRelease?.(action.requestId);
            })
            .catch(() => undefined);
          return;
        }
        if (!authenticated) return;
        if (action.type === "set-presence") {
          void realtime.setPresence(action.status).then((sent) => {
            if (sent)
              setPresenceOverride({ sessionUserId, profileStatus, presence: action.status });
          });
          return;
        }
        const snapshot = calls.getSnapshot();
        if (snapshot.status === "connected" && !snapshot.deafened)
          void calls.setMicrophone(!snapshot.microphoneEnabled).catch(() => undefined);
      }),
    [authenticated, calls, platform, profileStatus, realtime, sessionUserId],
  );

  return null;
}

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
            <DesktopStateBridge />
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
