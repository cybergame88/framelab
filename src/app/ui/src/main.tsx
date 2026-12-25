import { createRoot } from "react-dom/client";
import "@xyflow/react/dist/style.css";
import "./style.css";
import { App } from "./App";
import { connect, useStore } from "./store";

connect();
/** Đổi ngôn ngữ thì dựng lại toàn bộ, để không sót chữ nào đã được ghi nhớ. */
const Root = () => <App key={useStore((s) => s.lang)} />;
createRoot(document.getElementById("root")!).render(<Root />);
