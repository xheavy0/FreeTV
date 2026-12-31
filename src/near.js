// What is far below the window is not drawn yet: eleven rows of cards and their
// logos cost more than the whole rest of the start.
import { useEffect, useRef, useState } from "react";

const waiting = new Map();
let watcher;

/** `[ref, near]`: whether the element has come near the window, once and for all. */
export function useNear() {
  const ref = useRef(null);
  const [near, setNear] = useState(false);
  useEffect(() => {
    const el = ref.current;
    watcher ||= new IntersectionObserver(
      (all) => {
        for (const { target, isIntersecting } of all)
          if (isIntersecting) {
            waiting.get(target)?.(true);
            watcher.unobserve(target);
          }
      },
      // Around the window, and around what scrolls inside of it.
      { rootMargin: "320px", scrollMargin: "320px" },
    );
    waiting.set(el, setNear);
    watcher.observe(el);
    return () => {
      waiting.delete(el);
      watcher.unobserve(el);
    };
  }, []);
  return [ref, near];
}
