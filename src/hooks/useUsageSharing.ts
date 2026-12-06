import { api } from "../api";
import type { UsageSharing } from "../protocol/types";
import { sharedValue } from "./sharedValue";

/** Before it has loaded: the switches are off and nothing says sharing is unavailable. */
const UNKNOWN: UsageSharing = {
  share_usage_metrics: false,
  share_conversation_history: false,
  unavailable: false,
  identity: null,
  trouble: null,
};

const usageSharing = sharedValue(() => api.getUsageSharing(), UNKNOWN);

/** What is shared with CIP; the app's initial state until it has loaded. */
export const useUsageSharing = usageSharing.use;

/** Shows the state a toggle returned wherever `useUsageSharing` is used. */
export const showUsageSharing = usageSharing.show;

/** Asks the core for it again: a revocation the service reported while draining changes it
 * behind the app's back, and no toggle was touched to say so. */
export const reloadUsageSharing = usageSharing.reload;
