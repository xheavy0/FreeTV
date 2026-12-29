import React from "react";
import { createRoot } from "react-dom/client";
import App from "./App.jsx";
import { read } from "./prefs";
import { installTooltips } from "./tooltip";
import { speak } from "./words";
import "./design.css";
import "./app.css";

// Before anything is drawn: texts are made while drawing.
speak(read().language);
installTooltips();
createRoot(document.getElementById("root")).render(<App />);
