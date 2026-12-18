import { getVersion } from "@tauri-apps/api/app";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { reactive } from "vue";

const releasesUrl = "https://github.com/StreadChou/StrMusic/releases/latest";

export const update = reactive({
  supported: isTauri(),
  current: "",
  release: null,
  checking: false,
  downloading: "",
  progress: 0,
  message: "",
  error: "",
});

export async function loadAppVersion() {
  if (!update.supported || update.current) return;
  try {
    update.current = await getVersion();
  } catch {
    update.error = "读取应用版本失败";
  }
}

export async function checkForUpdates() {
  if (!update.supported || update.checking || update.downloading) return;
  update.checking = true;
  update.release = null;
  update.message = "";
  update.error = "";
  try {
    await loadAppVersion();
    update.release = await invoke("check_app_update");
  } catch (error) {
    update.error = String(error);
  } finally {
    update.checking = false;
  }
}

export async function downloadUpdate(name) {
  if (update.downloading || !update.release?.packages.some(item => item.name === name)) return;
  update.downloading = name;
  update.progress = 0;
  update.message = "";
  update.error = "";
  const progress = new Channel();
  progress.onmessage = percent => {
    update.progress = percent;
  };
  try {
    const result = await invoke("download_app_update", {
      version: update.release.version,
      name,
      progress,
    });
    if (result === "saved") {
      update.message = "安装包已通过校验并保存，请打开文件完成安装。";
    } else {
      update.message = update.progress === 100 ? "已取消保存" : "已取消下载";
    }
  } catch (error) {
    update.error = String(error);
  } finally {
    progress.onmessage = () => {};
    update.downloading = "";
  }
}

export async function cancelUpdateDownload() {
  if (!update.downloading || update.progress === 100) return;
  try {
    await invoke("cancel_app_update");
  } catch {
    update.error = "取消下载失败，请重试";
  }
}

export async function openReleasePage() {
  if (!update.supported) {
    window.open(releasesUrl, "_blank", "noopener,noreferrer");
    return;
  }
  try {
    await openUrl(releasesUrl);
  } catch {
    update.error = `请在浏览器中打开 ${releasesUrl}`;
  }
}
