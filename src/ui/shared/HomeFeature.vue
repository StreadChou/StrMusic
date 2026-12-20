<script setup>
import { ref, watch } from "vue";
import { loadSearchCover } from "../../logic/searchService";

const props = defineProps({
  feature: { type: Object, default: null },
  meta: { type: String, required: true },
  loading: Boolean,
  error: { type: String, default: "" },
  canRotate: Boolean,
});
const emit = defineEmits(["open", "rotate", "retry"]);
const image = ref("");
watch(() => props.feature?.cover, async (cover, _, onCleanup) => {
  let active = true;
  onCleanup(() => { active = false; });
  image.value = "";
  const result = await loadSearchCover(cover);
  if (active) image.value = result;
}, { immediate: true });
</script>

<template>
  <section class="feature" aria-label="今日推荐" :aria-busy="loading">
    <div v-if="image" class="art" aria-hidden="true">
      <img class="wash" :src="image" alt="" />
      <img class="photo" :src="image" alt="" />
    </div>
    <div class="copy">
      <div class="label">
        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M2 8v4m4-8v12m4-10v8m4-12v16m4-10v4" /></svg>
        今日推荐
      </div>
      <template v-if="feature">
        <h1 :title="feature.title">{{ feature.title }}</h1>
        <p>{{ meta }}</p>
        <button class="open" type="button" @click="emit('open', feature)">
          查看歌单
          <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M4 10h12m-5-5 5 5-5 5" /></svg>
        </button>
      </template>
      <p v-else-if="loading" role="status">正在加载歌单…</p>
      <template v-else>
        <p role="alert">{{ error || '暂时没有推荐歌单' }}</p>
        <button class="open" type="button" @click="emit('retry')">重新加载</button>
      </template>
    </div>
    <div v-if="canRotate" class="controls">
      <button type="button" aria-label="上一张推荐" @click="emit('rotate', -1)">
        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="m12 5-5 5 5 5" /></svg>
      </button>
      <button type="button" aria-label="下一张推荐" @click="emit('rotate', 1)">
        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="m8 5 5 5-5 5" /></svg>
      </button>
    </div>
  </section>
</template>

<style scoped>
.feature {
  position: relative;
  display: flex;
  align-items: center;
  min-height: clamp(234px, 21vw, 320px);
  padding: clamp(24px, 3vw, 46px);
  overflow: hidden;
  isolation: isolate;
  border-radius: 18px;
  color: white;
  background: #262632;
}
.art, .art::after, .art img { position: absolute; inset: 0; }
.art { z-index: -1; }
.art img { width: 100%; height: 100%; object-fit: cover; }
.art .wash { filter: blur(48px); transform: scale(1.25); }
.art .photo {
  left: auto;
  width: 68%;
  object-position: center 57%;
  mask-image: linear-gradient(90deg, transparent, black 40%);
}
.art::after {
  content: "";
  background: linear-gradient(90deg, #080910a6, #08091050 46%, transparent 76%), linear-gradient(transparent 55%, #06060a42);
}
.copy { width: 58%; }
.label, button, .controls { display: flex; gap: 8px; align-items: center; }
.label { font-size: 14px; font-weight: 560; color: #ffffffe0; }
svg { width: 18px; height: 18px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.label svg { color: #ff8191; stroke-width: 2.4; }
h1 {
  display: -webkit-box;
  margin: 14px 0 8px;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  font-size: clamp(26px, 3vw, 44px);
  font-weight: 680;
  letter-spacing: -.03em;
  line-height: 1.25;
  overflow-wrap: anywhere;
}
p { margin: 0; color: #ffffffc9; line-height: 1.5; font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
p[role] { margin-top: 16px; white-space: normal; overflow-wrap: anywhere; }
button {
  justify-content: center;
  border: 0;
  border-radius: 24px;
  cursor: pointer;
  color: white;
  transition: background-color .16s ease;
}
.open { margin-top: 26px; min-height: 38px; padding: 0 18px; background: white; color: #19191f; font-weight: 600; font-size: 14px; }
.open::before { content: ""; position: absolute; inset: 0; }
.open:hover { background: #f3eff0; }
.controls { position: absolute; right: 22px; bottom: 22px; }
.controls button { width: 34px; height: 34px; background: #09091055; border: 1px solid #ffffff55; backdrop-filter: blur(10px); }
.controls button:hover { background: #090910a0; }
@media (max-width: 760px), (pointer: coarse) {
  .controls button { width: 40px; height: 40px; }
}
.mobile-shell .feature {
  margin: 10px 16px 0;
  padding: 21px;
  min-height: clamp(235px, 64vw, 298px);
  align-items: flex-end;
}
.mobile-shell .art .photo { width: 100%; mask-image: none; }
.mobile-shell .art::after { background: linear-gradient(180deg, #0001, #05050a33 20%, #07070dbd 86%); }
.mobile-shell .copy { width: 100%; }
.mobile-shell .label { font-size: 13px; }
.mobile-shell h1 { margin: 9px 0 5px; font-size: clamp(23px, 6vw, 30px); }
.mobile-shell p { font-size: 12px; }
.mobile-shell .open { margin-top: 18px; min-height: 40px; font-size: 13px; }
.mobile-shell .controls { right: 18px; bottom: 21px; }
@media (orientation: landscape) and (max-height: 540px) {
  .mobile-shell .feature {
    min-height: clamp(130px, calc(100dvh - var(--m-dock-clearance) - var(--m-safe-top) - 74px), 202px);
    padding: 14px 18px;
    align-items: center;
  }
  .mobile-shell .art .photo { width: 66%; mask-image: linear-gradient(90deg, transparent, black 44%); }
  .mobile-shell .art::after { background: linear-gradient(90deg, #080910bd, #08091044 64%, #08091022); }
  .mobile-shell .copy { width: 72%; }
  .mobile-shell h1 { margin: 5px 0 2px; font-size: 21px; -webkit-line-clamp: 1; }
  .mobile-shell .open { margin-top: 8px; min-height: 36px; }
  .mobile-shell .controls { bottom: 14px; }
}
</style>
