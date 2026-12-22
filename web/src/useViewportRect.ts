import { useCallback, useEffect, useRef } from "react";

import { setViewportRect } from "./api";
import type { RectInput } from "./types";

export function useViewportRect(overlayOpen: boolean) {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const frameRef = useRef<number | null>(null);
  const visibleRef = useRef(true);
  const overlayOpenRef = useRef(false);

  const sendRect = useCallback(() => {
    const element = stageRef.current;
    if (!element) {
      return;
    }
    const rect = element.getBoundingClientRect();
    const inView =
      rect.width > 4 &&
      rect.height > 4 &&
      rect.bottom > 0 &&
      rect.right > 0 &&
      rect.top < window.innerHeight &&
      rect.left < window.innerWidth;
    const payload: RectInput = {
      x: rect.left,
      y: rect.top,
      width: rect.width,
      height: rect.height,
      visible: inView && visibleRef.current && !overlayOpenRef.current,
      scale: window.devicePixelRatio || 1,
    };
    setViewportRect(payload).catch((error) => {
      console.error("set_viewport_rect failed", error);
    });
  }, []);

  const scheduleSync = useCallback(() => {
    if (frameRef.current !== null) {
      return;
    }
    frameRef.current = window.requestAnimationFrame(() => {
      frameRef.current = null;
      sendRect();
    });
  }, [sendRect]);

  useEffect(() => {
    overlayOpenRef.current = overlayOpen;
    scheduleSync();
  }, [overlayOpen, scheduleSync]);

  useEffect(() => {
    const element = stageRef.current;
    if (!element) {
      return;
    }
    const observer = new ResizeObserver(scheduleSync);
    observer.observe(element);
    window.addEventListener("resize", scheduleSync);
    window.addEventListener("scroll", scheduleSync, true);
    window.visualViewport?.addEventListener("resize", scheduleSync);
    scheduleSync();

    return () => {
      if (frameRef.current !== null) {
        window.cancelAnimationFrame(frameRef.current);
        frameRef.current = null;
      }
      observer.disconnect();
      window.removeEventListener("resize", scheduleSync);
      window.removeEventListener("scroll", scheduleSync, true);
      window.visualViewport?.removeEventListener("resize", scheduleSync);
      setViewportRect({
        x: 0,
        y: 0,
        width: 0,
        height: 0,
        visible: false,
        scale: window.devicePixelRatio || 1,
      }).catch(() => undefined);
    };
  }, [scheduleSync]);

  return { stageRef };
}
