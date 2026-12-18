import { ref } from "vue";
import { defaultDiscoverySource } from "../../logic/platformOptions";

export const profilePageState = {
  activeSection: ref("liked"),
  scrollTop: 0,
};

export const discoverPageState = {
  source: ref(defaultDiscoverySource),
  sort: ref("hot"),
  tag: ref(""),
  primaryFilter: ref("default"),
  secondaryMode: ref("hidden"),
  secondaryMenuName: ref(""),
  secondaryMenuTags: ref([]),
  displayedItems: ref([]),
  catalogMeta: ref(null),
  scrollTop: 0,
};
