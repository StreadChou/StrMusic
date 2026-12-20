<script setup>
import { ref } from "vue";
import MusicSourceList from "../../shared/settings/MusicSourceList.vue";
import MusicSourceEditor from "../../shared/settings/MusicSourceEditor.vue";
import MusicSourceDialog from "./MusicSourceDialog.vue";

const editor = ref(null);

function notify(message, tone) {
  window.Quasar.Notify.create({
    message,
    type: tone === "error" ? "negative" : "positive",
    icon: false,
    position: "top-right",
    timeout: tone === "error" ? 4200 : 2500,
  });
}
</script>

<template>
  <MusicSourceList @open="editor.open($event)" @notify="notify" />
  <MusicSourceEditor ref="editor" :dialog="MusicSourceDialog" @notify="notify" />
</template>
