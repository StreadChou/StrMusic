import { toTraditionalChinese } from "./chineseTextService";

function lyricsText(value, traditional) {
  const text = String(value || "");
  return traditional ? toTraditionalChinese(text) : text;
}

export function buildLyricDisplayLines(lines, settings = {}) {
  const traditional = Boolean(settings.playbackTraditional);
  const showTranslation = Boolean(settings.showTranslation);
  const showRomanization = Boolean(settings.showRomanization);
  const swap = Boolean(settings.swapTranslationAndRomanization);

  return (Array.isArray(lines) ? lines : []).map((line) => {
    const extras = [];
    if (showRomanization && line.romanization) {
      extras.push({ kind: "romanization", text: lyricsText(line.romanization, traditional) });
    }
    if (showTranslation && line.translation) {
      extras.push({ kind: "translation", text: lyricsText(line.translation, traditional) });
    }
    if (swap) extras.reverse();
    return {
      timeMs: line.timeMs,
      text: lyricsText(line.text, traditional),
      extras,
      words: (line.words || []).map((word) => ({
        ...word,
        text: lyricsText(word.text, traditional),
      })),
    };
  });
}

export function findActiveLyricLineIndex(lines, positionMs) {
  let low = 0;
  let high = lines.length - 1;
  let result = -1;
  while (low <= high) {
    const middle = (low + high) >> 1;
    if (lines[middle].timeMs <= positionMs) {
      result = middle;
      low = middle + 1;
    } else {
      high = middle - 1;
    }
  }
  return result;
}

export function statusBarLyricText(line, traditional = false) {
  return line ? lyricsText(line.text, traditional) : "";
}
