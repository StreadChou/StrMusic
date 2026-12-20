<script setup>
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { MAX_SLEEP_MINUTES, usePlayerStore } from "../../logic/playerStore";
import { useNavigation } from "../../logic/navigation";

const props = defineProps({ mobile: Boolean });
const emit = defineEmits(["open"]);
const player = usePlayerStore();
const navigation = useNavigation();
const dialog = ref(null);
const custom = ref("");
const error = ref("");
const busy = ref(false);
const now = ref(Date.now());
const active = computed(() => player.sleepDeadline > 0);
const countdown = computed(() => {
  const seconds = Math.max(0, Math.ceil((player.sleepDeadline - now.value) / 1000));
  const parts = [Math.floor(seconds / 60) % 60, seconds % 60];
  if (seconds >= 3600) parts.unshift(Math.floor(seconds / 3600));
  return parts.map(value => String(value).padStart(2, "0")).join(":");
});
const label = computed(() => active.value ? `定时关闭，剩余 ${countdown.value}` : "定时关闭");

watch(() => player.sleepDeadline, (deadline, _, onCleanup) => {
  if (!deadline) return;
  function refresh() { now.value = Date.now(); }
  refresh();
  const interval = window.setInterval(refresh, 1000);
  document.addEventListener("visibilitychange", refresh);
  onCleanup(() => {
    window.clearInterval(interval);
    document.removeEventListener("visibilitychange", refresh);
  });
}, { immediate: true });

function open() {
  custom.value = "";
  error.value = "";
  now.value = Date.now();
  emit("open");
  dialog.value.showModal();
}

function dismiss() {
  if (!dialog.value?.open) return false;
  dialog.value.close();
  return true;
}

async function apply(minutes) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    await player.setSleepTimer(minutes);
    dismiss();
  } catch (cause) {
    error.value = String(cause?.message || cause || "定时设置失败，请重试");
  } finally {
    busy.value = false;
  }
}

function submit() {
  if (!/^\d+$/.test(custom.value) || Number(custom.value) < 1 || Number(custom.value) > MAX_SLEEP_MINUTES) {
    error.value = `请输入 1 至 ${MAX_SLEEP_MINUTES} 的整数分钟数`;
    return;
  }
  void apply(Number(custom.value));
}

if (props.mobile) {
  navigation.setPlayerBackHandler(dismiss);
  onBeforeUnmount(() => navigation.setPlayerBackHandler(null));
}
</script>

<template>
  <button type="button" class="sleep-trigger" :class="{ mobile, active }" :aria-label="label"
    :aria-pressed="active" aria-haspopup="dialog" @click="open">
    <svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="12" cy="14" r="8.5" />
      <path d="M10 2h4m-2 0v3.5m6 2.5 2-2m-8 4v4l2.5 1.5" />
    </svg>
    <span v-if="active" aria-hidden="true">{{ countdown }}</span>
    <q-tooltip v-if="!mobile" :delay="350" anchor="top middle" self="bottom middle">{{ label }}</q-tooltip>
  </button>
  <Teleport to="body">
    <dialog ref="dialog" class="sleep-dialog" :class="{ mobile }" aria-label="定时关闭"
      @click.self="dismiss" @keydown.esc.stop.prevent="dismiss">
      <section tabindex="-1" autofocus>
        <header>
          <h2>定时关闭</h2>
          <button type="button" class="close" aria-label="关闭" @click="dismiss">
            <svg viewBox="0 0 20 20" aria-hidden="true" stroke="currentColor" stroke-linecap="round" stroke-width="1.6"><path d="m5 5 10 10M5 15 15 5" /></svg>
          </button>
        </header>
        <div v-if="active" class="remaining">
          <span>将在 <strong role="timer">{{ countdown }}</strong> 后暂停</span>
          <button type="button" :disabled="busy" @click="apply(0)">取消定时</button>
        </div>
        <p v-else>选择时长，到点自动暂停播放</p>
        <div class="presets">
          <button v-for="minutes in [10, 15, 30, 45, 60, 90]" :key="minutes" type="button"
            :disabled="busy" @click="apply(minutes)">{{ minutes }} 分钟</button>
        </div>
        <form @submit.prevent="submit">
          <label>
            <input v-model.trim="custom" aria-label="自定义分钟数" inputmode="numeric" autocomplete="off"
              placeholder="自定义时长" :disabled="busy" @input="error = ''" />分钟
          </label>
          <button type="submit" :disabled="busy || !custom">{{ active ? '重新计时' : '开始计时' }}</button>
        </form>
        <p v-if="error" class="error" role="alert">{{ error }}</p>
      </section>
    </dialog>
  </Teleport>
</template>

<style scoped>
.sleep-trigger, .sleep-dialog button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  padding: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
  font: inherit;
}
.sleep-trigger {
  flex: none;
  width: 28px;
  height: 28px;
  gap: 4px;
  border-radius: 6px;
  font-size: 11px;
  font-variant-numeric: tabular-nums;
}
.sleep-trigger svg { width: 17px; height: 17px; flex: none; }
.sleep-trigger.mobile {
  width: 40px;
  height: 40px;
  border-radius: 24px;
  border: 1px solid #ffffff14;
  background: #ffffff0a;
  color: #ffffffa8;
}
.sleep-trigger.mobile svg { width: 19px; height: 19px; }
.sleep-trigger.active { width: auto; padding: 0 7px; color: #ff748a; background: #ff526b17; }
.sleep-dialog {
  width: min(380px, 100% - 32px);
  max-width: none;
  max-height: calc(100dvh - 32px);
  padding: 0;
  color: #f5f5f8;
  background: #1d1e27;
  border: 1px solid #ffffff1a;
  border-radius: 18px;
  box-shadow: 0 16px 60px #0007;
  font-size: 14px;
  overscroll-behavior: contain;
}
.sleep-dialog::backdrop { background: #05060b99; backdrop-filter: blur(6px); }
.sleep-dialog.mobile {
  width: min(520px, 100% - var(--m-safe-left) - var(--m-safe-right));
  max-height: calc(100dvh - var(--m-safe-top) - 8px);
  margin: auto auto 0;
  border-radius: 22px 22px 0 0;
  background: #17181f;
  font-size: 15px;
}
section { padding: 18px 20px 22px; outline: none; }
.mobile section { padding: 12px 18px calc(18px + var(--m-safe-bottom)); }
header, .remaining, form, label { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
h2 { margin: 0; font-size: 19px; line-height: 1.4; font-weight: 600; letter-spacing: 0; }
.sleep-dialog .close { width: 34px; height: 34px; background: #ffffff0e; border-radius: 50%; color: #c0c1cc; }
.mobile .close { width: 40px; height: 40px; }
.close svg { width: 17px; height: 17px; }
p, .remaining, label { margin: 0; color: #b9bac7; font-size: 13px; }
.remaining strong { color: white; font-size: 16px; font-weight: 550; font-variant-numeric: tabular-nums; }
.remaining button { min-height: 40px; color: #ff7e91; }
.presets { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; margin: 16px 0 12px; }
.sleep-dialog .presets button, .sleep-dialog form button, label { background: #ffffff0f; border-radius: 10px; min-height: 44px; }
label { flex: 1; min-width: 0; padding: 0 12px; white-space: nowrap; }
label:focus-within { box-shadow: inset 0 0 0 1px #ff748a; }
input { min-width: 0; width: 100%; padding: 0; background: transparent; border: 0; outline: none; color: white; font-size: 16px; }
input::placeholder { color: #a1a2b0; font-size: 14px; }
.sleep-dialog form button { padding: 0 14px; color: white; background: #ee405c; font-weight: 560; }
.sleep-dialog button:disabled { opacity: .45; cursor: default; }
.error { color: #ff93a4; margin-top: 10px; overflow-wrap: anywhere; }
@media (hover: hover) {
  .sleep-trigger:hover, .presets button:hover { background: #ffffff18; color: #ff748a; }
}
@media (orientation: landscape) and (max-height: 540px) {
  .mobile section { padding-block: 6px calc(10px + var(--m-safe-bottom)); }
  .presets { margin-block: 8px; }
}
@media (max-width: 355px), (orientation: landscape) and (max-width: 620px) {
  .sleep-trigger.mobile.active svg { display: none; }
}
</style>
