import * as Vue from "vue";
import quasarUmdUrl from "quasar/dist/quasar.umd.prod.js?url";

let quasarLoadPromise;

function loadScript(src) {
  return new Promise((resolve, reject) => {
    const script = document.createElement("script");

    script.src = src;
    script.dataset.quasarUmd = "true";
    script.onload = resolve;
    script.onerror = () => reject(new Error("无法加载 Quasar UMD 资源。"));
    document.head.appendChild(script);
  });
}

export async function installQuasar(app) {
  if (!window.Quasar) {
    window.Vue = Vue;
    quasarLoadPromise ??= loadScript(quasarUmdUrl);
    await quasarLoadPromise;
  }

  if (!window.Quasar) {
    throw new Error("Quasar UMD 未能完成初始化。");
  }

  app.use(window.Quasar, {
    config: {
      dark: true,
      brand: {
        primary: "#8b5cf6",
        secondary: "#2dd4bf",
        accent: "#f59e0b",
        dark: "#0b0d13",
        positive: "#2dd4bf",
        negative: "#fb7185",
        info: "#60a5fa",
        warning: "#fbbf24",
      },
    },
  });
}
