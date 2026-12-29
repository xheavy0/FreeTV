// Threadbot's labels for buttons: one small box over everything. It shows after
// a moment, and at once on the neighbour of a button that just had one.
let active = null,
  title = "",
  timer = 0,
  warm = 0,
  tip = null,
  gone = null;

export function hideTip() {
  clearTimeout(timer);
  gone?.disconnect();
  if (tip?.isConnected) warm = performance.now() + 350;
  tip?.remove();
  if (active && title && !active.hasAttribute("title")) active.title = title;
  active = null;
  title = "";
}

function show(button) {
  if (active === button) return;
  hideTip();
  const name = button.title || (button.textContent.trim() ? "" : button.getAttribute("aria-label"));
  if (!name || button.matches('[aria-expanded="true"]')) return;
  active = button;
  title = button.title;
  // Without it Windows would show a label of its own as well.
  if (title) button.removeAttribute("title");
  timer = setTimeout(
    () => {
      if (!button.isConnected || button.matches('[aria-expanded="true"]')) return hideTip();
      if (!tip) {
        tip = document.createElement("div");
        tip.className = "rail-tip";
        tip.setAttribute("role", "tooltip");
        tip.popover = "manual";
      }
      tip.textContent = button.title || title || name;
      if (button.title) {
        title = button.title;
        button.removeAttribute("title");
      }
      // A modal window lies over everything outside of it. In the top layer the
      // place is counted from the page, not from that window.
      (button.closest("dialog") || document.body).append(tip);
      tip.showPopover();
      const r = button.getBoundingClientRect(),
        w = tip.offsetWidth,
        h = tip.offsetHeight;
      const left = r.left + (r.width - w) / 2,
        top = r.top >= h + 16 ? r.top - h - 8 : r.bottom + 8;
      tip.style.left = Math.max(8, Math.min(left, innerWidth - w - 8)) + "px";
      tip.style.top = Math.max(8, Math.min(top, innerHeight - h - 8)) + "px";
      gone ??= new MutationObserver(() => active?.isConnected || hideTip());
      gone.observe(document.body, { subtree: true, childList: true });
    },
    performance.now() < warm ? 60 : 250,
  );
}

export function installTooltips() {
  document.addEventListener("pointerover", (e) => {
    const button = e.target instanceof Element && e.target.closest("button");
    if (button && e.pointerType !== "touch" && !e.buttons) show(button);
  });
  document.addEventListener("focusin", (e) => e.target instanceof HTMLButtonElement && e.target.matches(":focus-visible") && show(e.target));
  const leave = (e) => active?.contains(e.target) && !(e.relatedTarget instanceof Node && active.contains(e.relatedTarget)) && hideTip();
  document.addEventListener("pointerout", leave);
  document.addEventListener("focusout", leave);
  for (const type of ["pointerdown", "wheel", "scroll", "keydown"]) document.addEventListener(type, hideTip, { capture: true, passive: true });
  addEventListener("blur", hideTip);
  addEventListener("resize", hideTip);
}
