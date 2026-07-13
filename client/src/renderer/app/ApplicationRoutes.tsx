import { Navigate, Route, Routes } from "react-router-dom";

import { FoundationView } from "./FoundationView";

export default function ApplicationRoutes() {
  return (
    <Routes>
      <Route path="/welcome" element={<FoundationView />} />
      <Route path="*" element={<Navigate replace to="/welcome" />} />
    </Routes>
  );
}
