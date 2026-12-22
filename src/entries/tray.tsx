import React from "react";
import ReactDOM from "react-dom/client";
import "../styles/liquid-glass.css";
import { TrayFlyoutApp } from "../windows/TrayFlyoutApp";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <TrayFlyoutApp />
  </React.StrictMode>
);
