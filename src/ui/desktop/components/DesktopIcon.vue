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
  source: "m12 3 9 4.5-9 4.5-9-4.5L12 3ZM3 12l9 4.5 9-4.5M3 16.5 12 21l9-4.5",
  settings: "M12 15.5a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Zm7.4-3.5a7.6 7.6 0 0 0-.1-1.2l2-1.5-2-3.4-2.4 1a7.7 7.7 0 0 0-2-1.2L14.6 3h-4l-.3 2.7a7.7 7.7 0 0 0-2 1.2l-2.4-1-2 3.4 2 1.5a7.6 7.6 0 0 0 0 2.4l-2 1.5 2 3.4 2.4-1a7.7 7.7 0 0 0 2 1.2l.3 2.7h4l.3-2.7a7.7 7.7 0 0 0 2-1.2l2.4 1 2-3.4-2-1.5c.1-.4.1-.8.1-1.2Z",
  link: "M10 13a4 4 0 0 0 5.7 0l2.3-2.3A4 4 0 0 0 12.3 5L11 6.2M14 11a4 4 0 0 0-5.7 0l-2.3 2.3A4 4 0 0 0 11.7 19L13 17.8",
  file: "M6 3h8l4 4v14H6zM14 3v5h5",
  up: "m6 14 6-6 6 6",
  down: "m6 10 6 6 6-6",
  edit: "m4 20 4.2-1 10.6-10.6-3.2-3.2L5 15.8 4 20ZM14 6.8l3.2 3.2",
  music: "M14 4v11.2a3.5 3.5 0 1 1-2-3.2V6l8-2v9.2a3.5 3.5 0 1 1-2-3.2V4h-4Z",
  previous: "m15 5-7 7 7 7M8 5v14",
  next: "m9 5 7 7-7 7m7-14v14",
  repeat: "M17 2l4 4-4 4M3 11V9a3 3 0 0 1 3-3h15M7 22l-4-4 4-4m14-1v2a3 3 0 0 1-3 3H3",
  shuffle: "m3 5 4 0 10 14h4m0 0-4-4m4 4-4 4M3 19h4L17 5h4",
  queue: "M4 5h11M4 9h11M4 13h7M17 13v6m-3-3h6",
  close: "m6 6 12 12M18 6 6 18",
  play: "m8 5 11 7-11 7V5Z",
  pause: "M8 5v14m8-14v14",
  volume: "M4 10h4l5-4v12l-5-4H4zM16 9a4 4 0 0 1 0 6m2-8a7 7 0 0 1 0 10",
  menu: "M4 7h16M4 12h16M4 17h16",
};
</script>

<template>
  <svg class="desktop-icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path :d="paths[name] ?? paths.music" /></svg>
</template>
