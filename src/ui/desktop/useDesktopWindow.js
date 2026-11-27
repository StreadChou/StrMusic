import { onBeforeUnmount, onMounted, ref } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export function useDesktopWindow() {
  const native = isTauri() && Boolean(window.Quasar.Platform.is.desktop);
  const current = native ? getCurrentWindow() : null;
  const maximized = ref(false);
  const fullscreen = ref(false);
  let revision = 0;

  async function syncState() {
    const request = ++revision;
    const state = await Promise.all([current.isMaximized(), current.isFullscreen()]);
    if (request === revision) [maximized.value, fullscreen.value] = state;
  }

  function refresh() {
    syncState().catch((error) => console.warn("无法读取窗口状态", error));
  }

  onMounted(() => {
    if (!current) return;
    document.documentElement.classList.add("native-desktop");
    window.addEventListener("resize", refresh);
    refresh();
  });
  onBeforeUnmount(() => {
    revision++;
    document.documentElement.classList.remove("native-desktop");
    window.removeEventListener("resize", refresh);
  });

  async function windowAction(action) {
    if (!current) return;
    try {
      if (action === "close") await current.close();
      if (action === "minimize") await current.minimize();
      if (action === "maximize") {
        await current.toggleMaximize();
        refresh();
      }
    } catch (error) {
      console.error("窗口操作失败", error);
      window.Quasar.Notify.create({
        message: "窗口操作未完成，请重试。",
        type: "negative",
        icon: false,
      });
    }
  }

  return { native, maximized, fullscreen, windowAction };
}
