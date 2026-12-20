<script setup>
import { ref } from "vue";
import MusicSourceList from "../../shared/settings/MusicSourceList.vue";
import MusicSourceEditor from "../../shared/settings/MusicSourceEditor.vue";
import { showMobileToast } from "../useMobileToast";
import MobileSheet from "./MobileSheet.vue";

const editor = ref(null);

function openEditor(source) {
  showMobileToast("");
  editor.value.open(source);
}

defineExpose({ goBack: () => editor.value.goBack() });
</script>

<template>
  <MusicSourceList @open="openEditor" @notify="showMobileToast" />
  <MusicSourceEditor ref="editor" :dialog="MobileSheet" mobile @notify="showMobileToast" />
</template>
