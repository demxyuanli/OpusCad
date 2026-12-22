import { useCallback, useEffect, useState } from "react";

type UseInlineConfirmOptions = {
  disabled?: boolean;
};

export function useInlineConfirm<T>({ disabled = false }: UseInlineConfirmOptions = {}) {
  const [pending, setPending] = useState<T | null>(null);

  const cancel = useCallback(() => setPending(null), []);

  const request = useCallback(
    (next: T) => {
      if (disabled) {
        return;
      }
      setPending(next);
    },
    [disabled],
  );

  useEffect(() => {
    if (disabled) {
      setPending(null);
    }
  }, [disabled]);

  useEffect(() => {
    if (!pending) {
      return;
    }
    const handleKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key !== "Escape") {
        return;
      }
      event.stopPropagation();
      setPending(null);
    };
    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [pending]);

  return { pending, request, cancel };
}
