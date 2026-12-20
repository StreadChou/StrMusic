import { watch } from "vue";
import { routeHash } from "../../logic/routes";

function revealSelection(element) {
  const selected = element.querySelector('[aria-pressed="true"]');
  if (!selected) return;
  const bounds = element.getBoundingClientRect();
  const item = selected.getBoundingClientRect();
  if (item.left < bounds.left || item.right > bounds.right) {
    element.scrollLeft += item.left - bounds.left - (bounds.width - item.width) / 2;
  }
  if (item.top < bounds.top || item.bottom > bounds.bottom) {
    element.scrollTop += item.top - bounds.top - (bounds.height - item.height) / 2;
  }
}

export const vRevealSelection = {
  mounted: revealSelection,
  updated(element, { value, oldValue }) {
    if (value !== oldValue) revealSelection(element);
  },
};

// KeepAlive preserves page components, but a detached scroll container can lose its offset.
export function usePageScroll(host, route) {
  const positions = new WeakMap();
  const containers = () => host.value?.querySelectorAll("main, [data-page-scroll]") || [];
  watch(route, (current, previous) => {
    if (current.name === previous.name) return;
    const hash = routeHash(previous);
    for (const element of containers()) {
      positions.set(element, { hash, left: element.scrollLeft, top: element.scrollTop });
    }
  });
  watch(() => route.value.name, () => {
    const hash = routeHash(route.value);
    for (const element of containers()) {
      const position = positions.get(element);
      if (position?.hash === hash) element.scrollTo(position.left, position.top);
    }
  }, { flush: "post" });
}
