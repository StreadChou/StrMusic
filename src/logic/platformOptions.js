import { platformDefinitions } from "./platformRegistry";
import { platformDisplayName } from "./settingsStore";

function platformOption(id) {
  return Object.freeze({
    id,
    get label() {
      return platformDisplayName(id);
    },
  });
}

export const searchPlatforms = Object.freeze(
  platformDefinitions.map(({ id }) => platformOption(id)),
);

export const discoveryPlatforms = Object.freeze(
  ["wy", "kg", "tx", "kw", "mg"].map(platformOption),
);
export const defaultDiscoverySource = discoveryPlatforms[0].id;
