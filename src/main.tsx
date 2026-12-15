import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "@fontsource/geist-mono/500.css";

// In the app the window is Liquid Glass and the page is see-through; in a
// browser (npm run dev) there's no glass, so the page paints its own dark.
if (!("__TAURI_INTERNALS__" in window)) document.documentElement.classList.add("web");

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
