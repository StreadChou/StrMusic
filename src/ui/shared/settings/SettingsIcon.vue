<script setup>
defineProps({ name: { type: String, required: true } });

const paths = {
  playback: "M3 15v-3a9 9 0 1 1 18 0v3M3 14a2 2 0 0 1 2-2h2a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H5a2 2 0 0 1-2-2zm18 0a2 2 0 0 0-2-2h-2a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2a2 2 0 0 0 2-2z",
  quality: "M3 10v4m4.5-8v12M12 3v18m4.5-14v10m4.5-7v4",
  lyrics: "M6 4h12a3 3 0 0 1 3 3v9a3 3 0 0 1-3 3h-6l-5 3v-3H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3ZM7.5 9h9m-9 5h6",
  platforms: "M3.5 6A2.5 2.5 0 0 1 6 3.5h6l9 9-8.5 8.5-9-9ZM9 8a1 1 0 1 0-2 0 1 1 0 0 0 2 0Z",
  sources: "m12 3 9.5 5-9.5 5-9.5-5L12 3ZM2.5 12l9.5 5 9.5-5m-19 4 9.5 5 9.5-5",
  link: "M10 13a4 4 0 0 0 5.7 0l2.3-2.3A4 4 0 0 0 12.3 5L11 6.2M14 11a4 4 0 0 0-5.7 0l-2.3 2.3A4 4 0 0 0 11.7 19L13 17.8",
  file: "M6 3h8l5 5v12a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1ZM14 3v5h5M9 13h6m-6 4h4",
  more: "M5 12h.01M12 12h.01M19 12h.01",
  edit: "m4 20 4.2-1 10.6-10.6-3.2-3.2L5 15.8 4 20ZM14 6.8l3.2 3.2",
  trash: "M4 7h16M9 7V4h6v3m-8 0 1 13h8l1-13M10 11v5m4-5v5",
  sync: "M6 17a4.5 4.5 0 0 1-.5-8.9A7 7 0 0 1 19 9a4.1 4.1 0 0 1 0 8M12 11v10m-3.5-6.5L12 11l3.5 3.5",
  language: "M21 12a9 9 0 1 0-18 0 9 9 0 1 0 18 0ZM3 12h18M12 3c-5 5-5 13 0 18 5-5 5-13 0-18Z",
  update: "M21 12a9 9 0 1 0-18 0 9 9 0 1 0 18 0ZM12 16V8m-4 4 4-4 4 4",
  check: "m5 12 4.5 4.5L19 7",
  up: "m6 15 6-6 6 6",
  down: "m6 9 6 6 6-6",
  grip: "M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01",
  external: "M14 4h6v6m0-6-9 9M19 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h5",
  plus: "M12 5v14M5 12h14",
};
</script>

<template>
  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-linecap="round"
    stroke-linejoin="round" :stroke-width="name === 'grip' ? 3 : 1.8" aria-hidden="true" focusable="false">
    <path :d="paths[name]" />
  </svg>
</template>
