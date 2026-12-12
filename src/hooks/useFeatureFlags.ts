import { api } from "../api";
import type { FeatureFlags } from "../protocol/types";
import { sharedValue } from "./sharedValue";

const featureFlags = sharedValue<FeatureFlags>(() => api.listFeatureFlags(), {
  flags: [],
  entering_ids: false,
});

/** The listed feature flags; none until they have loaded. */
export const useFeatureFlags = featureFlags.use;

/** Asks the core again which flags are listed and on. */
export const reloadFeatureFlags = featureFlags.reload;
