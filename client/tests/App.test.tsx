import "@testing-library/jest-dom/vitest";
import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "../src/renderer/App.js";
describe("App", () => it("renders the foundation message", () => { render(<App />); expect(screen.getByRole("heading", {name: "OrbitChat"})).toBeInTheDocument(); }));
