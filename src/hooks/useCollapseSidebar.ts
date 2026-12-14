import { useSidebar } from "@/components/ui/sidebar";
import { useEffect, useEffectEvent } from "react";

/** Below this window width, a tool sheet beside the full navigation sheet leaves the Conversation
 * under 600px. */
const SMALL_WINDOW = 1280;

/** Collapses the navigation sheet while the calling component is mounted in a window narrower
 * than `SMALL_WINDOW`, and opens it again afterwards unless the user opened it in the meantime. */
export function useCollapseSidebar() {
  const { open, setOpen } = useSidebar();
  // `setOpen` changes whenever `open` does, so the effect reads both through effect events:
  // depending on them would run its cleanup, and reopen the sidebar, right after it collapsed.
  const collapse = useEffectEvent(() => {
    if (window.innerWidth >= SMALL_WINDOW || !open) return false;
    setOpen(false);
    return true;
  });
  const reopen = useEffectEvent(() => {
    if (!open) setOpen(true);
  });

  useEffect(() => {
    if (!collapse()) return;
    return () => reopen();
  }, []);
}
