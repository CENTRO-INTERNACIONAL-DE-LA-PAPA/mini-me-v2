import { useEffect, useEffectEvent, useRef } from "react";
import { api } from "../../api";
import { useMiniMes } from "../../hooks/useMiniMes";
import { startPlayground } from "./playground";
import { pressKey } from "./sequence";

/** The playground behind Home; drops every Mini-Me on open (if the setting is on) and on the
 * summon keys. Nothing is remembered between visits. */
export function MiniMePlayground() {
  const miniMes = useMiniMes();
  const layer = useRef<HTMLDivElement>(null);

  const ids = miniMes.map((m) => m.id).join();
  const spawnAll = useEffectEvent((game: ReturnType<typeof startPlayground>) =>
    game.spawnAll(miniMes),
  );
  useEffect(() => {
    if (!layer.current || !ids) return;
    const game = startPlayground(layer.current);
    api
      .getHomeSettings()
      .then((home) => home.show_mini_mes && spawnAll(game))
      .catch(() => {});

    let recent: string[] = [];
    const keydown = (event: KeyboardEvent) => {
      const target = event.target;
      const typing =
        target instanceof HTMLElement &&
        (target.isContentEditable || target.closest("input, textarea, select"));
      if (typing) return;
      const result = pressKey(recent, event.key);
      recent = result.recent;
      if (result.matched) spawnAll(game);
    };
    window.addEventListener("keydown", keydown);
    return () => {
      window.removeEventListener("keydown", keydown);
      game.stop();
    };
  }, [ids]);

  return (
    <div ref={layer} aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden" />
  );
}
