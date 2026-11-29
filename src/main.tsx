import React from "react";
import ReactDOM from "react-dom/client";
import "./styles.css";
import { SettingsApp } from "./settings/SettingsApp";
import { Indicator } from "./indicator/Indicator";

const view = new URLSearchParams(window.location.search).get("view");
if (view === "indicator") document.documentElement.classList.add("indicator-root");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>{view === "indicator" ? <Indicator /> : <SettingsApp />}</React.StrictMode>,
);
