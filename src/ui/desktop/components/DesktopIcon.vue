<script setup>
defineProps({ name: { type: String, default: "music" } });

const paths = {
  home: "M3 10.8 12 3l9 7.8V21H3z M9 21v-6h6v6",
  search: "M20 20l-4-4m2-5a7 7 0 1 1-14 0 7 7 0 0 1 14 0Z",
  arrow: "M4 12h15m-6-6 6 6-6 6",
  clear: "m6 6 12 12M18 6 6 18",
  back: "m14 6-6 6 6 6",
  forward: "m10 6 6 6-6 6",
  podcasts: "M12 18.5a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3Zm-4.2-2.7a5.9 5.9 0 0 1 0-5.6m8.4 0a5.9 5.9 0 0 1 0 5.6M5 18.7a9.7 9.7 0 0 1 0-9.4m14 0a9.7 9.7 0 0 1 0 9.4",
  library_music: "M4 4h11v12.5a3.5 3.5 0 1 1-2-3.2V7H6v10.5a3.5 3.5 0 1 1-2-3.2V4Z",
  history: "M4 12a8 8 0 1 0 2.3-5.7L4 8.6M4 4v4.6h4.6M12 7v5l3 2",
  heart: "M12 20s-8-4.8-8-10.3a4.5 4.5 0 0 1 8-2.8 4.5 4.5 0 0 1 8 2.8C20 15.2 12 20 12 20Z",
  playlist: "M4 5h12M4 9h12M4 13h7M17 13v6m-3-3h6",
  ranking: "M5 19V9m7 10V5m7 14v-7",
  music: "M14 4v11.2a3.5 3.5 0 1 1-2-3.2V6l8-2v9.2a3.5 3.5 0 1 1-2-3.2V4h-4Z",
  previous: "m15 5-7 7 7 7M8 5v14",
  next: "m9 5 7 7-7 7m7-14v14",
  play: "m8 5 11 7-11 7V5Z",
  pause: "M8 5v14m8-14v14",
  volume: "M4 10h4l5-4v12l-5-4H4zM16 9a4 4 0 0 1 0 6m2-8a7 7 0 0 1 0 10",
  menu: "M4 7h16M4 12h16M4 17h16",
};
</script>

<template>
  <svg class="desktop-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path :d="paths[name] ?? paths.music" /></svg>
</template>
