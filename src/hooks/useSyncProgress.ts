import { useEffect, useState } from "react";
import { onEvent, SYNC_DONE, SYNC_PROGRESS, type SyncProgress } from "../api";

/** Progresso do "Sincronizar todos" em andamento, ou `null` quando parado. */
export function useSyncProgress() {
  const [progress, setProgress] = useState<SyncProgress | null>(null);
  useEffect(() => {
    const offProgress = onEvent<SyncProgress>(SYNC_PROGRESS, setProgress);
    const offDone = onEvent(SYNC_DONE, () => setProgress(null));
    return () => {
      offProgress();
      offDone();
    };
  }, []);
  return progress;
}
