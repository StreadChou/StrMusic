import { invoke, isTauri } from "@tauri-apps/api/core";

const MAX_STATUS_LYRIC_CHARS = 120;
let desiredText = "";
let lastSentText = null;
let flushing = false;

function normalizeText(value) {
  return Array.from(String(value || "").replace(/\s+/g, " ").trim())
    .slice(0, MAX_STATUS_LYRIC_CHARS)
    .join("");
}

async function flush() {
  if (flushing || !isTauri()) return;
  flushing = true;
  try {
    while (lastSentText !== desiredText) {
      const nextText = desiredText;
      await invoke("set_status_bar_lyric", { text: nextText });
      lastSentText = nextText;
    }
  } catch (error) {
    console.warn("菜单栏歌词更新失败", error);
    lastSentText = desiredText;
  } finally {
    flushing = false;
  }
}

export function setStatusBarLyric(value) {
  if (!isTauri()) return;
  desiredText = normalizeText(value);
  if (desiredText === lastSentText) return;
  void flush();
}
