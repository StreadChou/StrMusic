<script setup>
import { computed } from "vue";
import MobileCover from "./MobileCover.vue";
import MobileIcon from "./MobileIcon.vue";
import MobileUserCover from "./MobileUserCover.vue";

const props = defineProps({
  playlist: { type: Object, required: true },
  kind: { type: String, default: "remote" },
  featured: Boolean,
});
const emit = defineEmits(["open"]);

const isUser = computed(() => props.kind === "user" || props.kind === "liked");
const meta = computed(() => {
  const playlist = props.playlist;
  if (props.kind === "liked") return `${playlist.trackCount || 0} 首喜欢的歌曲`;
  if (props.kind === "user") return `${playlist.trackCount || 0} 首歌曲`;
  if (props.playlist?.play_count) return `${playlist.play_count} 播放`;
  return `${playlist.song_count || playlist.songCount || 0} 首歌曲`;
});
const subtitle = computed(() => {
  if (props.kind === "liked") return "只属于你的私人收藏";
  if (props.kind === "user") return props.playlist.author || "自建歌单";
  return props.playlist.author || "StrMusic 精选";
});
const detail = computed(() => {
  if (props.kind === "liked" || props.kind === "user") {
    return `${subtitle.value} · ${meta.value}`;
  }
  return "";
});
</script>

<template>
  <button
    type="button"
    :class="['m-playlist-card', { 'm-playlist-card--featured': featured }]"
    :aria-label="`打开歌单 ${playlist.title}`"
    @click="emit('open', playlist)"
  >
    <span class="m-playlist-card-art">
      <MobileUserCover v-if="isUser" :playlist="playlist" fill />
      <MobileCover
        v-else
        :cover="playlist.cover"
        fill
      />
      <span v-if="kind === 'liked'" class="m-playlist-card-heart">
        <MobileIcon name="heart" />
      </span>
      <span v-else class="m-playlist-card-play">
        <MobileIcon name="play" />
      </span>
    </span>
    <span class="m-playlist-card-copy">
      <strong :title="playlist.title">{{ playlist.title }}</strong>
      <span v-if="detail" class="m-playlist-card-detail" :title="detail">{{ detail }}</span>
      <template v-else>
        <span :title="subtitle">{{ subtitle }}</span>
        <small>{{ meta }}</small>
      </template>
    </span>
  </button>
</template>

<style scoped>
.m-playlist-card {
  display: grid;
  min-width: 0;
  gap: 9px;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.m-playlist-card-art {
  position: relative;
  display: block;
  overflow: hidden;
  width: 100%;
  aspect-ratio: 1;
  border: 1px solid rgba(255, 255, 255, .065);
  border-radius: 18px;
  background: rgba(255, 255, 255, .04);
  box-shadow: 0 16px 32px rgba(0, 0, 0, .18);
}

.m-playlist-card-art :deep(.m-cover),
.m-playlist-card-art :deep(.m-user-cover) {
  width: 100%;
  height: 100%;
  border-radius: 0;
}

.m-playlist-card-play,
.m-playlist-card-heart {
  position: absolute;
  right: 9px;
  bottom: 9px;
  display: grid;
  width: 30px;
  height: 30px;
  place-items: center;
  border: 1px solid rgba(255, 255, 255, .16);
  border-radius: 50%;
  background: rgba(7, 8, 12, .66);
  color: #fff;
  -webkit-backdrop-filter: blur(9px);
  backdrop-filter: blur(9px);
}

.m-playlist-card-play .mobile-icon,
.m-playlist-card-heart .mobile-icon {
  width: 13px;
  height: 13px;
}

.m-playlist-card-play .mobile-icon {
  margin-left: 1px;
  fill: currentColor;
}

.m-playlist-card-heart {
  border-color: rgba(255, 77, 99, .38);
  background: rgba(255, 77, 99, .82);
}

.m-playlist-card-copy {
  display: grid;
  min-width: 0;
  gap: 2px;
  padding: 0 2px;
}

.m-playlist-card-copy strong,
.m-playlist-card-copy span,
.m-playlist-card-copy small {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.m-playlist-card-copy strong {
  color: var(--m-text);
  font-size: 13px;
  font-weight: 620;
  line-height: 1.35;
}

.m-playlist-card-copy span {
  color: var(--m-muted);
  font-size: 10px;
}

.m-playlist-card-copy .m-playlist-card-detail {
  overflow: hidden;
  color: var(--m-faint);
  font-size: 9px;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.m-playlist-card-copy small {
  color: var(--m-faint);
  font-size: 9px;
}

.m-playlist-card:active .m-playlist-card-art {
  transform: scale(.975);
  transition: transform 160ms ease;
}

.m-playlist-card--featured {
  grid-column: span 2;
  gap: 12px;
}

.m-playlist-card--featured .m-playlist-card-art {
  aspect-ratio: 1.52;
  border-radius: 24px;
}

.m-playlist-card--featured .m-playlist-card-copy strong {
  font-size: 17px;
  font-weight: 680;
  letter-spacing: -.025em;
}

.m-playlist-card--featured .m-playlist-card-play {
  right: 14px;
  bottom: 14px;
  width: 42px;
  height: 42px;
  border-color: transparent;
  background: var(--m-red);
  box-shadow: 0 10px 24px rgba(255, 77, 99, .25);
}

.m-playlist-card--featured .m-playlist-card-play .mobile-icon {
  width: 17px;
  height: 17px;
}

@media (min-width: 560px) {
  .m-playlist-card--featured {
    grid-column: span 3;
  }
}
</style>
