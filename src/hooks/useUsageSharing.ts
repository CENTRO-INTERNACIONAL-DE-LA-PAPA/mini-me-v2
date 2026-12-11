import { api } from "../api";
import type { UsageSharing } from "../protocol/types";
import { sharedValue } from "./sharedValue";

const UNKNOWN: UsageSharing = {
  share_usage_data: true,
  unavailable: false,
  identity: null,
  trouble: null,
};

const usageSharing = sharedValue(() => api.getUsageSharing(), UNKNOWN);

export const useUsageSharing = usageSharing.use;

export const showUsageSharing = usageSharing.show;

export const reloadUsageSharing = usageSharing.reload;

