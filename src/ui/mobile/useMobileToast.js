import { reactive } from "vue";

export const mobileToast = reactive({
  visible: false,
  message: "",
  tone: "neutral",
});

let hideTimer = 0;

export function showMobileToast(message, tone = "neutral") {
  mobileToast.message = String(message || "");
  mobileToast.tone = tone;
  mobileToast.visible = Boolean(message);
  window.clearTimeout(hideTimer);
  if (!message) return;
  hideTimer = window.setTimeout(() => {
    mobileToast.visible = false;
  }, tone === "error" ? 4200 : 2600);
}
