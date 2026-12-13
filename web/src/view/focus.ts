// Where the focus is and where it goes back to: the keyboard is never left somewhere the eye is not.

const FOCUSABLE = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled])",
  "textarea:not([disabled])",
  "select:not([disabled])",
  '[tabindex]:not([tabindex="-1"])',
].join(", ");

/** The focusable descendants in tab order, skipping hidden ones (`offsetParent` is null). */
export function focusables(root: HTMLElement): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
    (node) => node.offsetParent !== null || node === document.activeElement,
  );
}

/** Focus the new page's heading, so a screen reader announces it; `tabindex="-1"` and `preventScroll` keep Tab and scroll out of it. */
export function announce(view: HTMLElement): void {
  const node = view.querySelector("h1") ?? view;
  // Focusable only while it holds the focus, so a heading announced draws as one never announced.
  if (!node.hasAttribute("tabindex")) {
    node.setAttribute("tabindex", "-1");
    node.addEventListener("blur", () => node.removeAttribute("tabindex"), { once: true });
  }
  node.focus({ preventScroll: true });
}
