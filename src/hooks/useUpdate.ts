import { useEffect, useState } from "react";
import { api, onEvent, UPDATE_STATUS, type UpdateStatus } from "../api";

/** Estado da atualização automática, ou `null` enquanto não chega do núcleo. */
export function useUpdate() {
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  useEffect(() => {
    api
      .updateStatus()
      .then(setStatus)
      .catch((e) => console.error("update_status falhou", e));
    return onEvent<UpdateStatus>(UPDATE_STATUS, setStatus);
  }, []);
  return status;
}
