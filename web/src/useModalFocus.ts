import { useEffect, useRef } from "react";
import type { RefObject } from "react";

const FOCUSABLE_SELECTOR = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "[tabindex]:not([tabindex='-1'])",
].join(",");

function focusableElements(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
    (element) =>
      element.getAttribute("aria-hidden") !== "true" &&
      (element.offsetParent !== null || element === document.activeElement),
  );
}

export function useModalFocus<T extends HTMLElement>(onEscape?: () => void): RefObject<T | null> {
  const ref = useRef<T | null>(null);
  const escapeRef = useRef(onEscape);
  escapeRef.current = onEscape;

  useEffect(() => {
    const root = ref.current;
    if (!root) {
      return;
    }
    const previous = document.activeElement as HTMLElement | null;
    const initial = root.querySelector<HTMLElement>("[data-autofocus='true']");
    const focusInitial = () => {
      if (initial && !initial.hasAttribute("disabled")) {
        initial.focus({ preventScroll: true });
        return;
      }
      const items = focusableElements(root);
      if (items.length > 0) {
        items[0].focus({ preventScroll: true });
      } else {
        root.focus({ preventScroll: true });
      }
    };
    const frame = window.requestAnimationFrame(focusInitial);
    const handleKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        escapeRef.current?.();
        return;
      }
      if (event.key !== "Tab") {
        return;
      }
      const items = focusableElements(root);
      if (items.length === 0) {
        event.preventDefault();
        root.focus({ preventScroll: true });
        return;
      }
      const first = items[0];
      const last = items[items.length - 1];
      const active = document.activeElement;
      if (event.shiftKey && (active === first || !root.contains(active))) {
        event.preventDefault();
        last.focus({ preventScroll: true });
      } else if (!event.shiftKey && (active === last || !root.contains(active))) {
        event.preventDefault();
        first.focus({ preventScroll: true });
      }
    };
    document.addEventListener("keydown", handleKeyDown, true);
    return () => {
      window.cancelAnimationFrame(frame);
      document.removeEventListener("keydown", handleKeyDown, true);
      if (previous && previous.isConnected) {
        previous.focus({ preventScroll: true });
      }
    };
  }, []);

  return ref;
}
