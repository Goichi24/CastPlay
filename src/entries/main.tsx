import React from "react";
import ReactDOM from "react-dom/client";
import "../styles/liquid-glass.css";
import { MainApp } from "../windows/MainApp";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <MainApp />
  </React.StrictMode>
);
