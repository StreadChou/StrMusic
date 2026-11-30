<script setup>
defineProps({
  modelValue: Boolean,
  disabled: Boolean,
  label: { type: String, default: "" },
});
const emit = defineEmits(["update:modelValue"]);
</script>

<template>
  <button
    type="button"
    role="switch"
    :class="['mobile-switch', { 'is-active': modelValue }]"
    :aria-checked="modelValue"
    :aria-label="label"
    :disabled="disabled"
    @click="emit('update:modelValue', !modelValue)"
  >
    <span aria-hidden="true"></span>
  </button>
</template>

<style scoped>
.mobile-switch {
  position: relative;
  width: 43px;
  height: 25px;
  flex: 0 0 43px;
  padding: 0;
  border: 1px solid rgba(255, 255, 255, .12);
  border-radius: 999px;
  background: rgba(255, 255, 255, .08);
  cursor: pointer;
  transition: background 160ms ease, border-color 160ms ease;
}

.mobile-switch span {
  position: absolute;
  top: 3px;
  left: 3px;
  width: 17px;
  height: 17px;
  border-radius: 50%;
  background: #f2f0eb;
  box-shadow: 0 2px 5px rgba(0, 0, 0, .28);
  transition: transform 180ms cubic-bezier(.22, 1, .36, 1);
}

.mobile-switch.is-active {
  border-color: rgba(255, 77, 99, .58);
  background: var(--m-red);
}

.mobile-switch.is-active span {
  transform: translateX(18px);
}

.mobile-switch:disabled {
  cursor: not-allowed;
  opacity: .42;
}
</style>
