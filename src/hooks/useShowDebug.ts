import { api } from "../api";
import { sharedValue } from "./sharedValue";

const showDebug = sharedValue(() => api.getAiSettings().then((s) => s.show_debug), false);

export const useShowDebug = showDebug.use;

export const refreshShowDebug = showDebug.show;
