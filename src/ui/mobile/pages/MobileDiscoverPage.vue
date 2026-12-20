<script setup>
import { vRevealSelection } from "../../shared/usePageScroll";
import { computed, ref, watch } from "vue";
import { discoveryPlatforms } from "../../../logic/platformOptions";
import { usePlaylistCatalog } from "../../../logic/usePlaylistCatalog";
import MobileAppHeader from "../components/MobileAppHeader.vue";
import MobileIcon from "../components/MobileIcon.vue";
import MobilePlaylistCard from "../components/MobilePlaylistCard.vue";

const emit = defineEmits([
  "search",
  "open-menu",
  "open-profile",
  "open-playlist",
]);
const props = defineProps({ route: { type: Object, required: true } });
const {
  source, sort, tag, primaryFilter, page, loading, error, totalPages, displayedItems,
  sortOptions, primaryFilters, activeChildTags, activeGroup, changePage, retry,
  chooseSource, chooseSort, choosePrimaryFilter, chooseTag,
} = usePlaylistCatalog(() => props.route, { append: true });
const pageScroll = ref(null);
const currentSource = computed(() => discoveryPlatforms.find(item => item.id === source.value));
const activePrimaryName = computed(() => activeGroup.value?.name || "全部");
const activeTagName = computed(() => activeChildTags.value.find(item => item.id === tag.value)?.name);
const expanded = ref(false);
const expandedChildMenuVisible = computed(() => activeChildTags.value.length && (expanded.value || !tag.value));
const compactChildMenuVisible = computed(() => activeChildTags.value.length && !expandedChildMenuVisible.value);
const hasMore = computed(() => page.value < totalPages.value);
const baseHasItems = computed(() => displayedItems.value.length > 0);
watch([source, sort, primaryFilter, tag], () => {
  expanded.value = false;
  if (pageScroll.value) pageScroll.value.scrollTop = 0;
});

function loadMore() {
  if (hasMore.value && !loading.value) changePage(page.value + 1);
}

</script>

<template>
  <main ref="pageScroll" class="mobile-page-scroll discover-page" aria-label="歌单">
    <div class="mobile-page-body">
      <MobileAppHeader
        @open-menu="emit('open-menu')"
        @search="emit('search', $event)"
        @open-profile="emit('open-profile')"
      />

      <section class="discover-navigation" aria-label="歌单筛选">
        <div class="discover-primary-row">
          <label class="discover-platform-picker">
            <select
              :value="source"
              aria-label="选择音乐平台"
              @change="chooseSource($event.target.value)"
            >
              <option
                v-for="platform in discoveryPlatforms"
                :key="platform.id"
                :value="platform.id"
              >{{ platform.label }}</option>
            </select>
            <MobileIcon name="down" />
          </label>

          <nav v-reveal-selection="activeGroup" data-page-scroll class="discover-primary-tabs" aria-label="歌单一级分类">
            <button
              type="button"
              :class="{ 'is-active': primaryFilter === 'default' }"
              :aria-pressed="primaryFilter === 'default'"
              @click="choosePrimaryFilter('default')"
            >全部</button>
            <button
              v-for="filter in primaryFilters"
              :key="filter.id"
              type="button"
              :class="{ 'is-active': primaryFilter === filter.id }"
              :aria-pressed="primaryFilter === filter.id"
              @click="choosePrimaryFilter(filter.id)"
            >{{ filter.name }}</button>
          </nav>
        </div>

        <Transition name="discover-child-compact">
          <div
            v-if="compactChildMenuVisible"
            class="discover-child-collapse discover-child-compact-collapse"
          >
            <div class="discover-child-compact" aria-label="歌单二级分类">
              <span class="discover-child-compact-label">{{ activePrimaryName }}</span>
              <div v-reveal-selection="tag" data-page-scroll class="discover-child-compact-tags">
                <button
                  v-for="item in activeChildTags"
                  :key="item.id"
                  type="button"
                  :class="{ 'is-active': tag === item.id }"
                  :aria-pressed="tag === item.id"
                  @click="expanded = false; chooseTag(item.id)"
                >{{ item.name }}</button>
              </div>
              <button
                type="button"
                class="discover-child-compact-expand"
                aria-label="展开二级分类"
                @click="expanded = true"
              >
                <MobileIcon name="down" />
              </button>
            </div>
          </div>
        </Transition>
      </section>

      <header class="discover-toolbar">
        <div class="discover-caption">
          <span>{{ currentSource?.label }}</span>
          <i aria-hidden="true"></i>
          <strong>{{ activePrimaryName }}</strong>
          <template v-if="activeTagName">
            <i aria-hidden="true"></i>
            <em>{{ activeTagName }}</em>
          </template>
        </div>
        <div v-if="sortOptions.length > 1" class="discover-sort" aria-label="排序方式">
          <button
            v-for="option in sortOptions"
            :key="option.id"
            type="button"
            :class="{ 'is-active': (sort || sortOptions[0]?.id) === option.id }"
            @click="chooseSort(option.id)"
          >{{ option.name }}</button>
        </div>
      </header>

      <Transition
        name="discover-child-menu"
        mode="out-in"
      >
        <div
          v-if="expandedChildMenuVisible"
          :key="primaryFilter"
          class="discover-child-collapse discover-child-menu-collapse"
        >
          <section class="discover-child-menu" aria-label="歌单二级分类">
            <header class="discover-child-menu-head">
              <span>{{ activePrimaryName }}</span>
              <small>选择二级分类</small>
            </header>
            <div class="discover-child-options">
              <button
                v-for="item in activeChildTags"
                :key="item.id"
                type="button"
                :class="{ 'is-active': tag === item.id }"
                :aria-pressed="tag === item.id"
                @click="expanded = false; chooseTag(item.id)"
              >{{ item.name }}</button>
            </div>
          </section>
        </div>
      </Transition>

      <template v-if="!expandedChildMenuVisible">
        <div
          v-if="loading && !baseHasItems"
          class="discover-skeleton-grid"
          aria-busy="true"
        >
          <div v-for="index in 5" :key="index" :class="{ 'is-featured': index === 1 }">
            <span class="m-skeleton"></span>
            <span class="m-skeleton"></span>
            <span class="m-skeleton"></span>
          </div>
        </div>

        <div v-else-if="error && !baseHasItems" class="m-state">
          <span class="m-state-mark"><MobileIcon name="close" /></span>
          <strong>歌单加载失败</strong>
          <p>{{ error }}</p>
          <button type="button" class="m-secondary-button" @click="retry">重新加载</button>
        </div>

        <section v-else-if="baseHasItems" class="discover-grid" aria-label="歌单列表">
          <MobilePlaylistCard
            v-for="(item, index) in displayedItems"
            :key="`${item.source}-${item.id}`"
            :playlist="item"
            :featured="index === 0"
            @open="emit('open-playlist', $event)"
          />
        </section>

        <div v-else class="m-state">
          <span class="m-state-mark"><MobileIcon name="playlist" /></span>
          <strong>这里暂时没有歌单</strong>
          <p>换一个平台或标签，再听听看。</p>
        </div>

        <div v-if="error && baseHasItems" class="discover-inline-error" role="alert">
          <span>{{ error }}</span>
          <button type="button" @click="retry">重试</button>
        </div>

        <footer v-if="hasMore && baseHasItems && !error" class="discover-more">
          <button type="button" class="m-secondary-button" :disabled="loading" @click="loadMore">
            <span v-if="loading" class="m-spinner"></span>
            <template v-else>
              再看一些<MobileIcon name="down" />
            </template>
          </button>
        </footer>
        <p v-else-if="baseHasItems && !error" class="discover-end">已显示全部歌单</p>
      </template>
    </div>
  </main>
</template>

<style scoped>
.discover-page {
  background:
    radial-gradient(circle at 92% 1%, rgba(240, 191, 135, .07), transparent 28%),
    transparent;
}

.discover-navigation {
  padding-top: 14px;
}

.discover-primary-row {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 9px;
  padding: 0 18px;
}

.discover-platform-picker {
  position: relative;
  display: flex;
  width: 108px;
  min-width: 108px;
  height: 38px;
  flex: 0 0 108px;
  align-items: center;
  border: 1px solid rgba(255, 255, 255, .09);
  border-radius: 13px;
  background: rgba(255, 255, 255, .045);
  color: #e7e4df;
  transition: border-color 160ms ease, background 160ms ease;
}

.discover-platform-picker:focus-within {
  border-color: rgba(255, 77, 99, .4);
  background: rgba(255, 255, 255, .07);
}

.discover-platform-picker select {
  width: 100%;
  height: 100%;
  padding: 0 29px 0 12px;
  border: 0;
  outline: 0;
  appearance: none;
  background: transparent;
  color: inherit;
  font: inherit;
  font-size: 13px;
  font-weight: 610;
  cursor: pointer;
}

.discover-platform-picker option {
  background: #171920;
  color: #f7f6f3;
}

.discover-platform-picker > .mobile-icon {
  position: absolute;
  right: 10px;
  width: 13px;
  height: 13px;
  pointer-events: none;
  color: #858691;
}

.discover-primary-tabs {
  display: flex;
  min-width: 0;
  flex: 1;
  align-items: center;
  gap: 3px;
  overflow-x: auto;
  scrollbar-width: none;
}

.discover-primary-tabs::-webkit-scrollbar,
.discover-child-compact-tags::-webkit-scrollbar {
  display: none;
}

.discover-primary-tabs button {
  min-height: 38px;
  flex: 0 0 auto;
  padding: 0 11px;
  border: 0;
  border-radius: 12px;
  background: transparent;
  color: #858692;
  font: inherit;
  font-size: 11px;
  font-weight: 570;
  white-space: nowrap;
  cursor: pointer;
  transition: background 180ms ease, color 180ms ease, transform 160ms ease;
}

.discover-primary-tabs button:active {
  transform: scale(.94);
}

.discover-primary-tabs button.is-active {
  background: rgba(255, 77, 99, .13);
  color: #ffd4da;
}

.discover-child-collapse {
  display: grid;
  grid-template-rows: 1fr;
  overflow: hidden;
  contain: layout paint;
  will-change: grid-template-rows;
}

.discover-child-collapse > * {
  min-height: 0;
}

.discover-child-compact-collapse {
  margin: 8px 18px 0;
}

.discover-child-menu-collapse {
  margin: 15px 18px 0;
}

.discover-child-compact {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 8px;
  padding: 6px 7px 6px 10px;
  overflow: hidden;
  border: 1px solid rgba(255, 77, 99, .13);
  border-radius: 14px;
  background: rgba(255, 77, 99, .055);
  transform-origin: top center;
}

.discover-child-compact-label {
  flex: 0 0 auto;
  color: #c1a6aa;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 11px;
  letter-spacing: .08em;
}

.discover-child-compact-tags {
  display: flex;
  min-width: 0;
  flex: 1;
  gap: 5px;
  overflow-x: auto;
  scrollbar-width: none;
}

.discover-child-compact-tags button {
  min-height: 27px;
  flex: 0 0 auto;
  padding: 0 9px;
  border: 1px solid transparent;
  border-radius: 999px;
  background: transparent;
  color: #888994;
  font: inherit;
  font-size: 12px;
  white-space: nowrap;
  cursor: pointer;
}

.discover-child-compact-tags button.is-active {
  border-color: rgba(255, 77, 99, .24);
  background: rgba(255, 77, 99, .15);
  color: #ffd1d8;
}

.discover-child-compact-expand {
  display: grid;
  width: 27px;
  height: 27px;
  flex: 0 0 27px;
  place-items: center;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: rgba(255, 255, 255, .045);
  color: #8d8e98;
  cursor: pointer;
}

.discover-child-compact-expand .mobile-icon {
  width: 12px;
  height: 12px;
}

.discover-child-compact-enter-active,
.discover-child-compact-leave-active {
  transition:
    grid-template-rows 320ms cubic-bezier(.2, .8, .2, 1),
    margin-top 320ms cubic-bezier(.2, .8, .2, 1);
}

.discover-child-compact-enter-from,
.discover-child-compact-leave-to {
  grid-template-rows: 0fr;
  margin-top: 0;
}

.discover-child-menu {
  padding: 14px;
  overflow: hidden;
  border: 1px solid rgba(255, 77, 99, .14);
  border-radius: 18px;
  background:
    linear-gradient(135deg, rgba(255, 77, 99, .075), rgba(255, 255, 255, .022));
  box-shadow: 0 14px 30px rgba(0, 0, 0, .13);
  transform-origin: top center;
}

.discover-child-menu-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 0 2px 9px;
}

.discover-child-menu-head span {
  color: #f0eae4;
  font-size: 13px;
  font-weight: 650;
}

.discover-child-menu-head small {
  padding-left: 8px;
  border-left: 1px solid rgba(255, 255, 255, .1);
  color: #8a7a7d;
  font-family: "SFMono-Regular", "Cascadia Code", monospace;
  font-size: 11px;
  letter-spacing: .08em;
}

.discover-child-options {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(90px, 1fr));
  gap: 7px;
}

.discover-child-options button {
  min-width: 0;
  min-height: 37px;
  overflow: hidden;
  padding: 0 11px;
  border: 1px solid transparent;
  border-radius: 11px;
  background: rgba(255, 255, 255, .045);
  color: #92939d;
  font: inherit;
  font-size: 13px;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
  transition: background 160ms ease, border-color 160ms ease, color 160ms ease;
}

.discover-child-options button:active {
  transform: scale(.97);
}

.discover-child-options button.is-active {
  border-color: rgba(255, 77, 99, .28);
  background: rgba(255, 77, 99, .16);
  color: #ffd1d8;
}

.discover-child-menu-enter-active,
.discover-child-menu-leave-active {
  transition:
    grid-template-rows 340ms cubic-bezier(.2, .8, .2, 1),
    margin-top 340ms cubic-bezier(.2, .8, .2, 1);
}

.discover-child-menu-enter-from,
.discover-child-menu-leave-to {
  grid-template-rows: 0fr;
  margin-top: 0;
}

.discover-toolbar {
  display: flex;
  min-width: 0;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 17px 20px 0;
  flex-wrap: wrap;
}

.discover-caption {
  display: flex;
  min-width: 0;
  align-items: center;
  gap: 7px;
  color: #72737f;
  font-size: 12px;
}

.discover-caption span,
.discover-caption strong,
.discover-caption em {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.discover-caption span {
  max-width: 84px;
}

.discover-caption strong {
  color: #b9b7bd;
  font-weight: 620;
}

.discover-caption em {
  color: #ff9aa7;
  font-style: normal;
}

.discover-caption i {
  width: 3px;
  height: 3px;
  flex: 0 0 3px;
  border-radius: 50%;
  background: #41424c;
}

.discover-sort {
  display: flex;
  flex: 0 0 auto;
  gap: 2px;
  padding: 3px;
  border: 1px solid rgba(255, 255, 255, .065);
  border-radius: 999px;
  background: rgba(255, 255, 255, .03);
}

.discover-sort button {
  min-height: 32px;
  padding: 0 8px;
  border: 0;
  border-radius: 999px;
  background: transparent;
  color: var(--m-muted);
  font: inherit;
  font-size: 12px;
  cursor: pointer;
}

.discover-sort button.is-active {
  background: rgba(255, 255, 255, .085);
  color: #f0eee9;
}

.discover-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 22px 13px;
  padding: 16px 18px 8px;
}

.discover-skeleton-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 22px 13px;
  padding: 23px 18px;
}

.discover-skeleton-grid > div {
  display: grid;
  gap: 8px;
}

.discover-skeleton-grid span:first-child {
  aspect-ratio: 1;
  border-radius: 18px;
}

@media (orientation: portrait) {
  .discover-skeleton-grid > div.is-featured { grid-column: 1 / -1; }
  .discover-skeleton-grid > div.is-featured span:first-child {
    aspect-ratio: 1.52;
    border-radius: 24px;
  }
}

.discover-skeleton-grid span:nth-child(2) {
  width: 80%;
  height: 12px;
}

.discover-skeleton-grid span:last-child {
  width: 48%;
  height: 8px;
}

.discover-inline-error {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  margin: 16px 18px 0;
  padding: 8px 12px;
  border: 1px solid rgba(255, 77, 99, .18);
  border-radius: 12px;
  color: #ff9ba7;
  font-size: 12px;
}

.discover-inline-error button {
  border: 0;
  background: transparent;
  color: #fff;
  font-size: 12px;
}

.discover-more {
  display: flex;
  justify-content: center;
  padding: 28px 20px 8px;
}

.discover-more .m-secondary-button {
  min-width: 150px;
}

.discover-more .mobile-icon {
  width: 13px;
  height: 13px;
}

.discover-more .m-spinner {
  width: 15px;
  height: 15px;
}

.discover-end {
  margin: 30px 0 11px;
  color: #50515c;
  font-size: 12px;
  text-align: center;
  letter-spacing: .06em;
}

@media (min-width: 560px) and (orientation: portrait) {
  .discover-grid,
  .discover-skeleton-grid {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

}

@media (orientation: landscape) {
  .discover-grid,
  .discover-skeleton-grid {
    grid-template-columns: repeat(auto-fill, minmax(128px, 1fr));
    gap: 16px 12px;
  }
  .discover-navigation { padding-top: 6px; }
  .discover-toolbar { padding-top: 8px; }
}

@media (prefers-reduced-motion: reduce) {
  .discover-child-menu-enter-active,
  .discover-child-menu-leave-active,
  .discover-child-compact-enter-active,
  .discover-child-compact-leave-active {
    transition: none;
  }
}
</style>
