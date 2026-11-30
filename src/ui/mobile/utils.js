export function mobileHash(value) {
  const text = String(value || "");
  let hash = 2166136261;
  for (let index = 0; index < text.length; index += 1) {
    hash ^= text.charCodeAt(index);
    hash = Math.imul(hash, 16777619);
  }
  return Math.abs(hash);
}

export function coverTone(seed) {
  const hash = mobileHash(seed);
  const hue = hash % 360;
  return {
    "--cover-hue": String(hue),
    "--cover-hue-alt": String((hue + 52 + (hash % 80)) % 360),
    "--cover-turn": `${(hash % 30) - 15}deg`,
  };
}

export function formatDuration(seconds) {
  const value = Math.max(0, Math.round(Number(seconds) || 0));
  if (!value) return "—";
  return `${String(Math.floor(value / 60)).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}`;
}

export function formatPlaybackTime(seconds) {
  const value = Math.max(0, Math.round(Number(seconds) || 0));
  return `${String(Math.floor(value / 60)).padStart(2, "0")}:${String(value % 60).padStart(2, "0")}`;
}

export function playlistIdentity(playlist) {
  if (!playlist) return "";
  if (playlist.kind === "liked") return "liked";
  return `${playlist.source || playlist.providerId || "local"}:${playlist.id || playlist.remoteId || ""}`;
}

export function coverSeed(item, fallback = "StrMusic") {
  return [
    item?.title,
    item?.name,
    item?.artist,
    item?.author,
    item?.id,
    fallback,
  ].filter(Boolean).join("·");
}
