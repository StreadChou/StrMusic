export const MAX_PLATFORM_NAME_LENGTH = 24;

export const platformDefinitions = Object.freeze([
  Object.freeze({ id: "kw", defaultName: "小莪音乐", originalName: "酷我音乐" }),
  Object.freeze({ id: "kg", defaultName: "小枸音乐", originalName: "酷狗音乐" }),
  Object.freeze({ id: "tx", defaultName: "ICQ音乐", originalName: "QQ音乐" }),
  Object.freeze({ id: "wy", defaultName: "某某云音乐", originalName: "网易云音乐" }),
  Object.freeze({ id: "mg", defaultName: "小沽音乐", originalName: "咪咕音乐" }),
]);

export const defaultPlatformNames = Object.freeze(
  Object.fromEntries(platformDefinitions.map((platform) => [platform.id, platform.defaultName])),
);

export const originalPlatformNames = Object.freeze(
  Object.fromEntries(platformDefinitions.map((platform) => [platform.id, platform.originalName])),
);

const platformsById = new Map(
  platformDefinitions.map((platform) => [platform.id, platform]),
);

export function platformDefinition(platformId) {
  return platformsById.get(String(platformId || "")) || null;
}

export function normalizePlatformName(value) {
  if (typeof value !== "string") return "";
  const name = value.trim();
  if (!name || [...name].length > MAX_PLATFORM_NAME_LENGTH) return "";
  if ([...name].some((character) => /\p{Cc}/u.test(character))) return "";
  return name;
}

export function platformNamesOrDefaults(names) {
  const normalized = { ...defaultPlatformNames };
  if (!names || typeof names !== "object") return normalized;
  for (const platform of platformDefinitions) {
    const name = normalizePlatformName(names[platform.id]);
    if (name) normalized[platform.id] = name;
  }
  return normalized;
}
