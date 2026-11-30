<script setup>
import MobileEmptyState from "./MobileEmptyState.vue";
import MobileTrackRow from "./MobileTrackRow.vue";

defineProps({
  tracks: { type: Array, default: () => [] },
  source: { type: String, default: "" },
  sourceName: { type: String, default: "" },
  indexMode: { type: String, default: "sequence" },
  sequenceStart: { type: Number, default: 1 },
  emphasizeTop: { type: Number, default: 0 },
  showCover: { type: Boolean, default: true },
  emptyTitle: { type: String, default: "暂时没有可播放的歌曲" },
  emptyDescription: { type: String, default: "" },
});
</script>

<template>
  <div v-if="tracks.length" class="mobile-track-list">
    <MobileTrackRow
      v-for="(track, index) in tracks"
      :key="`${track.source || source}:${track.id || index}:${index}`"
      :track="track"
      :index="index"
      :source="source"
      :source-name="sourceName"
      :rank="indexMode === 'rank' ? Number(track.rank) || sequenceStart + index : 0"
      :emphasize-top="emphasizeTop"
      :show-cover="showCover"
      :queue="tracks"
    />
  </div>
  <MobileEmptyState
    v-else
    icon="music"
    :title="emptyTitle"
    :description="emptyDescription"
  />
</template>

<style scoped>
.mobile-track-list {
  padding: 0 8px;
}
</style>
