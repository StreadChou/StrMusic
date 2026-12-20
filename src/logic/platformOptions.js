import { platformDefinitions } from "./platformRegistry";
import { platformDisplayName } from "./settingsStore";
import { defaultDiscoverySource } from "./routes";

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
  [defaultDiscoverySource, "kg", "tx", "kw", "mg"].map(platformOption),
);
export { defaultDiscoverySource };
