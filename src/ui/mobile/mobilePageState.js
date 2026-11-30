import { ref } from "vue";

export const profilePageState = {
  activeSection: ref("liked"),
  scrollTop: 0,
};

export const discoverPageState = {
  source: ref("kw"),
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
