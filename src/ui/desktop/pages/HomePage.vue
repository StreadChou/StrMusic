<script setup>
import { ref } from "vue";
import SearchField from "../components/SearchField.vue";

const emit = defineEmits(["search"]);
const query = ref("");

</script>

<template>
  <main class="home-content" aria-label="音乐搜索">
    <SearchField v-model="query" class="home-search" autofocus @search="emit('search', $event)" />
  </main>
</template>
