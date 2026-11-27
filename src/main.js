import "quasar/dist/quasar.prod.css";
import "./styles.css";

import App from "./App.vue";
import { createApp } from "vue";
import { initializeSettings } from "./logic/settingsStore";
import { installQuasar } from "./quasar";

async function bootstrap() {
  const app = createApp(App);

  await Promise.all([installQuasar(app), initializeSettings()]);
  app.mount("#app");
}

bootstrap().catch((error) => {
  console.error("StrMusic failed to start", error);

  const root = document.querySelector("#app");

  if (!root) {
    return;
  }

  const panel = document.createElement("main");
  const title = document.createElement("h1");
  const message = document.createElement("p");

  panel.className = "boot-error";
  title.textContent = "StrMusic 无法启动";
  message.textContent = "请重新打开应用；如果问题仍然存在，请查看控制台日志。";
  panel.append(title, message);
  root.replaceChildren(panel);
});
