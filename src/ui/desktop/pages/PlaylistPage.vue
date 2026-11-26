<script setup>
import { computed, ref } from "vue";
import { useFavoritePlaylists } from "../../../logic/favoritePlaylistStore";
import { usePlaylistTracks } from "../../../logic/usePlaylistTracks";
import { usePlayerStore } from "../../../logic/playerStore";
import DesktopIcon from "../components/DesktopIcon.vue";
import SearchCover from "../components/SearchCover.vue";

const props = defineProps({ playlist: { type: Object, required: true }, image: { type: String, default: null } });
const scrollArea = ref(null);
const { tracks, loading, error, nextPage, load } = usePlaylistTracks(props.playlist.source, props.playlist.id);
const player = usePlayerStore();
const { isFavoritePlaylist, toggleFavoritePlaylist } = useFavoritePlaylists();
const favorite = computed(() => isFavoritePlaylist(props.playlist));
const favoriteLoading = ref(false);
const favoriteError = ref("");
function duration(seconds) {
  return seconds ? `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}` : '—';
}
function toTrack(track) {
  return { ...track, source: props.playlist.source, source_name: props.playlist.source_name };
}
function isCurrentTrack(track) {
  return player.currentTrack?.id === track.id && player.currentTrack?.source === props.playlist.source;
}
function playTrack(track) {
  player.play(toTrack(track));
}
function playAll() {
  if (tracks.value.length) player.setQueue(tracks.value.map(toTrack), { index: 0, autoplay: true });
}
async function toggleFavorite() {
  if (favoriteLoading.value) return;
  favoriteLoading.value = true;
  favoriteError.value = "";
  try {
    await toggleFavoritePlaylist(props.playlist);
  } catch (cause) {
    favoriteError.value = String(cause?.message || cause || "收藏操作失败");
  } finally {
    favoriteLoading.value = false;
  }
}
</script>

<template>
  <main ref="scrollArea" class="playlist-page" aria-label="歌单详情">
    <header class="playlist-hero">
      <div class="hero-art"><img v-if="image" :src="image" alt="" /><DesktopIcon v-else name="playlist" /></div>
      <div class="hero-info">
        <small>{{ playlist.source_name }} · 歌单</small>
        <h1>{{ playlist.title }}</h1>
        <p v-if="playlist.description" class="hero-description" :title="playlist.description">{{ playlist.description }}</p>
        <p class="hero-meta">{{ playlist.author || '未知创建者' }}<span v-if="playlist.song_count"> · {{ playlist.song_count }} 首歌曲</span></p>
        <div class="hero-actions">
          <button type="button" :disabled="!tracks.length" title="将歌单加入播放列表并从第一首开始" @click="playAll"><DesktopIcon name="play" />播放全部</button>
          <button type="button" :aria-pressed="favorite" :disabled="favoriteLoading" :title="favorite ? '取消收藏' : '收藏歌单'" @click="toggleFavorite"><DesktopIcon name="heart" />{{ favorite ? '已收藏' : '收藏' }}</button>
        </div>
        <p v-if="favoriteError" class="favorite-error" role="alert">{{ favoriteError }}</p>
      </div>
    </header>
    <q-virtual-scroll v-if="tracks.length" type="table" flat square separator="none" class="playlist-tracks" aria-label="歌单曲目"
      :items="tracks" :scroll-target="scrollArea" :virtual-scroll-item-size="52" :table-colspan="4">
      <template #before><thead><tr><th scope="col">#</th><th scope="col">标题</th><th scope="col">专辑</th><th scope="col">时长</th></tr></thead></template>
      <template #default="{ item: track, index }"><tr :key="`${index}-${track.id}`" :class="{ 'playlist-track--active': isCurrentTrack(track) }" @click="playTrack(track)">
        <td class="track-index-cell"><span v-if="isCurrentTrack(track)" class="playing-wave" :class="{ 'is-paused': !player.isPlaying }" role="img" :aria-label="player.isPlaying ? '正在播放' : '已暂停'"><i aria-hidden="true"></i><i aria-hidden="true"></i><i aria-hidden="true"></i><i aria-hidden="true"></i></span><template v-else>{{ index + 1 }}</template></td><td><div class="track-info"><button type="button" class="track-play-button" aria-label="加入并播放" @click.stop="playTrack(track)"><SearchCover :cover="track.cover" /><span v-if="!isCurrentTrack(track)" class="track-play-overlay"><DesktopIcon name="play" /></span></button><div><strong>{{ track.title }}</strong><small>{{ track.artist || '未知歌手' }}</small></div></div></td>
        <td :title="track.album">{{ track.album || '—' }}</td><td>{{ duration(track.duration_seconds) }}</td>
      </tr></template>
    </q-virtual-scroll>
    <div class="track-status" aria-live="polite">
      <span v-if="loading">正在加载曲目…</span>
      <template v-else-if="error">{{ error }} <button type="button" @click="load">重试</button></template>
      <button v-else-if="nextPage" type="button" @click="load">加载更多曲目</button>
      <span v-else-if="!tracks.length">暂无可展示的曲目</span>
      <span v-else-if="playlist.song_count > tracks.length">平台公开了 {{ tracks.length }} 首曲目</span>
    </div>
  </main>
</template>

<style scoped>
.playlist-page { flex: 1; min-height: 0; overflow: auto; padding: 24px clamp(20px, 4vw, 42px); }
.playlist-hero { display: flex; gap: clamp(14px, 2.5vw, 28px); margin-bottom: 26px; }
.hero-art { position: relative; flex: 0 0 clamp(90px, 11vw, 124px); display: grid; place-items: center; overflow: hidden; border-radius: 10px; background: #ffffff14; }
.hero-art img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
.hero-art .desktop-icon { width: 35%; height: 35%; opacity: .5; }
.hero-info { min-width: 0; display: flex; flex-direction: column; align-items: flex-start; }
.hero-info h1 { font-size: clamp(20px, 2.5vw, 30px); line-height: 1.25; margin: 5px 0 8px; overflow-wrap: anywhere; }
.hero-description { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; margin: 0 0 6px; line-height: 1.5; font-size: 13px; }
.hero-info small, .hero-meta { color: #dddde2; font-size: 12px; }
.hero-meta { margin: 0; }
.hero-actions { display: flex; gap: 10px; margin-top: 4px; }
.hero-actions button, .track-status button { display: inline-flex; align-items: center; gap: 6px; color: white; background: #ffffff19; border: 1px solid #ffffff26; border-radius: 7px; padding: 7px 12px; font-size: 13px; }
.hero-actions button:first-child { background: var(--red); border-color: transparent; }
.hero-actions .desktop-icon { width: 15px; height: 15px; }
.hero-actions button[aria-pressed="true"] { border-color: rgba(250, 59, 85, .65); background: rgba(250, 59, 85, .16); color: #ffdce2; }
.favorite-error { margin: 8px 0 0; color: #ff9aa8; font-size: 11px; }
.playlist-tracks { background: transparent; box-shadow: none; }
.playlist-tracks :deep(table) { width: 100%; border-collapse: collapse; table-layout: fixed; font-size: 13px; }
.playlist-tracks th, .playlist-tracks td { padding: 7px 9px; text-align: left; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
.playlist-tracks th { border-bottom: 1px solid var(--line); font-size: 12px; color: #bfbfc6; font-weight: 500; }
.playlist-tracks th:first-child { width: 42px; }
.playlist-tracks th:nth-child(3) { width: 28%; }
.playlist-tracks th:last-child { width: 58px; }
.playlist-tracks tr:hover td { background: #ffffff08; }
.playlist-track--active td { background: rgba(250,59,85,.08); }
.track-index-cell { text-align: center; }
.playing-wave { display: inline-flex; height: 16px; align-items: flex-end; justify-content: center; gap: 2px; vertical-align: middle; }
.playing-wave i { width: 2px; height: 16px; border-radius: 999px; background: var(--red); transform-origin: bottom; animation: playing-wave .8s ease-in-out infinite alternate; }
.playing-wave i:nth-child(1) { height: 8px; animation-delay: -.5s; }
.playing-wave i:nth-child(2) { height: 14px; animation-delay: -.15s; animation-duration: .62s; }
.playing-wave i:nth-child(3) { height: 11px; animation-delay: -.38s; animation-duration: .72s; }
.playing-wave i:nth-child(4) { height: 6px; animation-delay: -.28s; animation-duration: .9s; }
.playing-wave.is-paused i { animation-play-state: paused; opacity: .65; }
@keyframes playing-wave { from { transform: scaleY(.35); } to { transform: scaleY(1); } }
.track-info { display: flex; gap: 10px; align-items: center; }
.track-play-button { position: relative; display: grid; width: 38px; height: 38px; flex: 0 0 38px; place-items: center; padding: 0; border: 0; border-radius: 6px; background: transparent; cursor: pointer; }
.track-play-button .song-cover { grid-area: 1 / 1; width: 38px; height: 38px; flex-basis: 38px; border-radius: 8px; }
.track-play-overlay { z-index: 1; display: grid; grid-area: 1 / 1; width: 24px; height: 24px; place-items: center; border-radius: 50%; background: rgba(250,59,85,.9); opacity: 0; transform: scale(.8); transition: opacity .16s ease, transform .16s ease; }
.track-play-button:hover .track-play-overlay { opacity: 1; transform: scale(1); }
.track-play-overlay .desktop-icon { width: 13px; height: 13px; color: #fff; }
.track-info > div { display: grid; min-width: 0; gap: 3px; }
.track-info strong, .track-info small { overflow: hidden; text-overflow: ellipsis; }
.track-info small, .track-status { color: #bfbfc6; }
.track-status { padding: 20px 0; text-align: center; font-size: 13px; }
@media (max-width: 540px) {
  .playlist-tracks :is(th,td):nth-child(3) { display: none; }
  .hero-actions { flex-wrap: wrap; }
}
@media (prefers-reduced-motion: reduce) {
  .playing-wave i { animation: none; }
}
</style>
