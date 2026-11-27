import { Converter } from "opencc-js/cn2t";

const conversionCache = new Map();
const maxCachedTexts = 5000;
let convertToTraditional = null;

function converter() {
  if (!convertToTraditional) {
    convertToTraditional = Converter({ from: "cn", to: "tw" });
  }
  return convertToTraditional;
}

export function toTraditionalChinese(value) {
  const source = String(value ?? "");
  if (!source) return "";
  if (conversionCache.has(source)) return conversionCache.get(source);
  const converted = converter()(source);
  conversionCache.set(source, converted);
  if (conversionCache.size > maxCachedTexts) {
    conversionCache.delete(conversionCache.keys().next().value);
  }
  return converted;
}
