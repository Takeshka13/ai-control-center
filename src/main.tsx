import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { AppShell } from "@/shell/app-shell";
import "@fontsource-variable/inter";
import "./index.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing application root");

createRoot(root).render(
  <StrictMode>
    <AppShell />
  </StrictMode>,
);
