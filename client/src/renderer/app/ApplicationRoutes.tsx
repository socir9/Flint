import { Navigate, Outlet, Route, Routes } from "react-router-dom";

import { AuthScreen } from "../features/auth/AuthScreen";
import { useWorkspace } from "../state/workspace";
import { FoundationView } from "./FoundationView";
import { StartupView } from "./StartupView";
import { WorkspaceShell } from "./WorkspaceShell";

function EntryRoute() {
  const { state } = useWorkspace();
  if (state.authStatus === "restoring") return <StartupView message="Restoring your session…" />;
  return <Navigate replace to={state.authStatus === "anonymous" ? "/auth" : "/app/friends"} />;
}

function AnonymousRoute() {
  const { state } = useWorkspace();
  if (state.authStatus === "restoring") return <StartupView message="Restoring your session…" />;
  if (state.authStatus === "ready") return <Navigate replace to="/app/friends" />;
  return <AuthScreen />;
}

function ProtectedRoute() {
  const { state } = useWorkspace();
  if (state.authStatus === "anonymous") return <Navigate replace to="/auth" />;
  if (state.authStatus !== "ready") return <StartupView message="Gathering your conversations…" />;
  return <Outlet />;
}

export default function ApplicationRoutes() {
  return (
    <Routes>
      <Route index element={<EntryRoute />} />
      <Route path="/welcome" element={<FoundationView />} />
      <Route path="/auth" element={<AnonymousRoute />} />
      <Route element={<ProtectedRoute />}>
        <Route path="/app/*" element={<WorkspaceShell />} />
      </Route>
      <Route path="*" element={<Navigate replace to="/" />} />
    </Routes>
  );
}
