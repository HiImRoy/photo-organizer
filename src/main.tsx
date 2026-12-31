import { createRoot } from "react-dom/client";

import App from "./App";
import "./styles.css";
// Unified visual layers. These must stay after styles.css: they intentionally
// override the legacy shells they replace, so source order is the contract.
import "./styles/shell.css";
import "./styles/dialogs.css";
import "./styles/organization.css";
import "./styles/marks.css";

const root = document.getElementById("root");
if (!root) throw new Error("Application root element is missing");

createRoot(root).render(<App />);
