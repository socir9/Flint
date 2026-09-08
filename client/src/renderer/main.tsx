import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import "@fontsource-variable/inter";
import "./styles/tokens.css";
import "./styles/global.css";
import "./styles/components.css";

const container = document.querySelector<HTMLDivElement>("#root");
if (!container) throw new Error("Renderer root was not found");

createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
