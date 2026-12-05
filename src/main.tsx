import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Dashboard } from "@/modules/dashboard/dashboard";
import "@fontsource-variable/inter";
import "./index.css";

const root = document.getElementById("root");
if (!root) throw new Error("Missing application root");

createRoot(root).render(
  <StrictMode>
    <Dashboard />
  </StrictMode>,
);
