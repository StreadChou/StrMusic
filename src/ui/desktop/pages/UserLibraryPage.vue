<script setup>
import { onMounted } from "vue";
import { useUserLibrary } from "../../../logic/userLibraryStore";
import DesktopIcon from "../components/DesktopIcon.vue";
import UserPlaylistCover from "../components/UserPlaylistCover.vue";

const emit = defineEmits(["open-liked", "open-playlist", "create-playlist"]);
const {
  likedPlaylist,
  playlists,
  loading,
  loaded,
  error,
  loadUserLibrary,
} = useUserLibrary();

onMounted(() => {
  void loadUserLibrary().catch(() => {});
});
</script>

<template>
  <main class="user-library-page" aria-label="我的音乐">
    <header class="user-library-heading">
      <div>
        <span class="user-library-kicker">LIBRARY / MINE</span>
        <h1>我的音乐</h1>
        <p>我喜欢的音乐和创建的歌单保存在本地。封面可以自动跟随歌曲，也可以上传并裁剪。</p>
      </div>
      <button type="button" class="user-library-create" @click="emit('create-playlist')">
        <DesktopIcon name="playlist" />创建歌单
      </button>
    </header>

    <div v-if="loading && !loaded" class="user-library-state" role="status">
      <q-spinner-dots color="primary" size="30px" />
      <span>正在读取本地音乐库…</span>
    </div>
    <div v-else-if="error" class="user-library-state user-library-state-error" role="alert">
      <span>{{ error }}</span>
      <button type="button" @click="loadUserLibrary({ force: true })">重试</button>
    </div>
    <template v-else>
      <section class="user-library-featured" aria-label="我喜欢的音乐">
        <button type="button" class="liked-library-card" @click="emit('open-liked')">
          <span class="liked-library-cover">
            <UserPlaylistCover :playlist="likedPlaylist" fill />
            <span class="liked-library-badge"><DesktopIcon name="heart" /></span>
          </span>
          <span class="liked-library-copy">
            <small>SPECIAL PLAYLIST</small>
            <strong>我喜欢的音乐</strong>
            <span>{{ likedPlaylist.trackCount }} 首歌曲</span>
            <span class="liked-library-description">{{ likedPlaylist.description || "从搜索和歌单中点击爱心，歌曲会出现在这里。" }}</span>
          </span>
        </button>
      </section>

      <section class="user-library-playlists" aria-label="我的歌单">
        <div class="user-library-section-title">
          <div>
            <span>MY PLAYLISTS</span>
            <strong>我的歌单</strong>
          </div>
          <span>{{ playlists.length }} 张</span>
        </div>
        <div v-if="playlists.length" class="user-library-grid">
          <button v-for="playlist in playlists" :key="playlist.id" type="button" class="user-playlist-card" @click="emit('open-playlist', playlist)">
            <div class="user-playlist-card-cover">
              <UserPlaylistCover :playlist="playlist" fill />
            </div>
            <strong :title="playlist.title">{{ playlist.title }}</strong>
            <span>{{ playlist.trackCount }} 首歌曲</span>
            <small v-if="playlist.description" :title="playlist.description">{{ playlist.description }}</small>
          </button>
        </div>
        <div v-else class="user-library-empty">
          <div><DesktopIcon name="playlist" /></div>
          <strong>还没有创建歌单</strong>
          <span>创建歌单后，可以从公开歌单 Fork，或使用歌曲列表中的喜欢按钮积累喜欢的音乐。</span>
          <button type="button" @click="emit('create-playlist')">创建第一张歌单</button>
        </div>
      </section>
    </template>
  </main>
</template>

<style scoped>
.user-library-page {
  display: flex;
  min-height: 0;
  flex: 1;
  flex-direction: column;
  overflow: auto;
  padding: 28px clamp(20px, 4vw, 46px) 34px;
}
.user-library-heading {
  display: flex;
  flex-shrink: 0;
  align-items: flex-end;
  justify-content: space-between;
  gap: 24px;
  margin-bottom: 24px;
}
.user-library-kicker, .user-library-section-title > div > span { color: var(--red); font-family: "SFMono-Regular", monospace; font-size: 9px; letter-spacing: .16em; }
.user-library-heading h1 { margin: 7px 0 8px; font-size: clamp(28px, 3.4vw, 40px); font-weight: 650; letter-spacing: -.05em; }
.user-library-heading p { max-width: 630px; margin: 0; color: var(--muted); font-size: 12px; line-height: 1.65; }
.user-library-create {
  display: inline-flex;
  min-height: 38px;
  flex: 0 0 auto;
  align-items: center;
  gap: 7px;
  padding: 0 13px;
  border: 0;
  border-radius: 8px;
  background: var(--red);
  color: #fff;
  font-size: 12px;
  cursor: pointer;
}
.user-library-create:hover { background: #ff4d65; }
.user-library-create .desktop-icon { width: 15px; height: 15px; }
.user-library-state { display: flex; flex: 1; min-height: 300px; flex-direction: column; align-items: center; justify-content: center; gap: 13px; color: var(--muted); font-size: 12px; }
.user-library-state-error button { padding: 6px 12px; border: 1px solid rgba(255, 255, 255, .14); border-radius: 6px; background: rgba(255, 255, 255, .05); color: var(--text); cursor: pointer; }
.user-library-featured { flex-shrink: 0; margin-bottom: 29px; }
.liked-library-card {
  display: flex;
  width: min(560px, 100%);
  align-items: center;
  gap: 19px;
  padding: 13px;
  border: 1px solid rgba(255, 255, 255, .1);
  border-radius: 14px;
  background:
    radial-gradient(circle at 12% 42%, rgba(250, 59, 85, .16), transparent 42%),
    rgba(255, 255, 255, .035);
  color: inherit;
  text-align: left;
  cursor: pointer;
  transition: border-color .18s ease, background .18s ease, transform .18s ease;
}
.liked-library-card:hover { border-color: rgba(250, 59, 85, .32); background-color: rgba(255, 255, 255, .055); transform: translateY(-1px); }
.liked-library-cover { position: relative; display: block; width: 118px; height: 118px; flex: 0 0 118px; overflow: hidden; border-radius: 10px; box-shadow: 0 14px 30px rgba(0, 0, 0, .25); }
.liked-library-badge { position: absolute; right: 7px; bottom: 7px; display: grid; width: 25px; height: 25px; place-items: center; border: 1px solid rgba(255, 255, 255, .25); border-radius: 50%; background: rgba(22, 16, 19, .76); color: #ff8697; backdrop-filter: blur(8px); }
.liked-library-badge .desktop-icon { width: 13px; height: 13px; fill: currentColor; stroke-width: 1.8; }
.liked-library-copy { display: grid; min-width: 0; gap: 5px; }
.liked-library-copy small { color: #ff8d9d; font-family: "SFMono-Regular", monospace; font-size: 8px; letter-spacing: .16em; }
.liked-library-copy strong { font-size: clamp(19px, 2.4vw, 25px); font-weight: 650; letter-spacing: -.025em; }
.liked-library-copy > span { color: var(--muted); font-size: 11px; }
.liked-library-copy .liked-library-description { display: -webkit-box; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 2; margin-top: 2px; line-height: 1.5; }
.user-library-playlists { flex-shrink: 0; }
.user-library-section-title { display: flex; align-items: flex-end; justify-content: space-between; gap: 16px; margin-bottom: 14px; }
.user-library-section-title > div { display: grid; gap: 5px; }
.user-library-section-title strong { font-size: 16px; font-weight: 620; }
.user-library-section-title > span { color: var(--muted); font-size: 11px; }
.user-library-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 22px 15px; }
.user-playlist-card { min-width: 0; padding: 0; border: 0; background: transparent; color: inherit; text-align: left; cursor: pointer; }
.user-playlist-card-cover { aspect-ratio: 1; margin-bottom: 9px; overflow: hidden; border-radius: 10px; background: rgba(255, 255, 255, .05); box-shadow: 0 10px 24px rgba(0, 0, 0, .18); transition: transform .22s ease, box-shadow .22s ease; }
.user-playlist-card:hover .user-playlist-card-cover { transform: translateY(-3px); box-shadow: 0 14px 28px rgba(0, 0, 0, .3); }
.user-playlist-card strong, .user-playlist-card > span, .user-playlist-card > small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.user-playlist-card strong { font-size: 13px; font-weight: 600; }
.user-playlist-card > span { margin-top: 4px; color: var(--muted); font-size: 11px; }
.user-playlist-card > small { margin-top: 3px; color: #797985; font-size: 10px; }
.user-library-empty { display: flex; min-height: 230px; flex-direction: column; align-items: center; justify-content: center; gap: 9px; border: 1px dashed rgba(255, 255, 255, .1); border-radius: 12px; color: var(--muted); text-align: center; }
.user-library-empty > div { display: grid; width: 48px; height: 48px; place-items: center; margin-bottom: 2px; border-radius: 50%; background: rgba(255, 255, 255, .05); color: #898995; }
.user-library-empty .desktop-icon { width: 21px; height: 21px; }
.user-library-empty strong { color: var(--text); font-size: 14px; font-weight: 560; }
.user-library-empty > span { max-width: 430px; font-size: 11px; line-height: 1.65; }
.user-library-empty button { margin-top: 5px; padding: 7px 11px; border: 1px solid rgba(250, 59, 85, .3); border-radius: 6px; background: rgba(250, 59, 85, .13); color: #ffc0c8; font-size: 11px; cursor: pointer; }
@media (max-width: 760px) {
  .user-library-page { padding: 22px 18px 28px; }
  .user-library-heading { align-items: flex-start; flex-direction: column; gap: 14px; }
  .liked-library-cover { width: 94px; height: 94px; flex-basis: 94px; }
  .user-library-grid { grid-template-columns: repeat(auto-fill, minmax(136px, 1fr)); gap: 18px 11px; }
}
@media (max-width: 450px) {
  .liked-library-card { align-items: flex-start; gap: 13px; padding: 10px; }
  .liked-library-cover { width: 82px; height: 82px; flex-basis: 82px; }
}
</style>
