import { createApp } from "vue";
import App from "./App.vue";
import "./styles.css";

const textInputTypes = new Set(["text", "search", "password", "email", "tel", "url", "number"]);

function isTextField(target: Element) {
  if (target instanceof HTMLInputElement) {
    return target.matches(":enabled") && textInputTypes.has(target.type);
  }
  if (target instanceof HTMLTextAreaElement) return target.matches(":enabled");
  return target instanceof HTMLElement && target.isContentEditable;
}

function isOverSelection(event: MouseEvent, target: Element) {
  if (target.closest("button, select, [role='checkbox'], [role='switch']")) return false;
  const selection = document.getSelection();
  if (!selection || selection.isCollapsed || !selection.containsNode(target, true)) return false;

  // Keyboard context menus can be anchored outside the highlighted glyphs.
  if (event.button <= 0 && !event.ctrlKey) return true;
  const { clientX, clientY } = event;
  return Array.from(selection.getRangeAt(0).getClientRects()).some((rect) =>
    clientX >= rect.left && clientX <= rect.right && clientY >= rect.top && clientY <= rect.bottom,
  );
}

// Use the document so dialogs and popovers teleported outside #app are covered too.
document.addEventListener("contextmenu", (event) => {
  const target = event.target;
  if (target instanceof Element && (isTextField(target) || isOverSelection(event, target))) return;
  event.preventDefault();
}, { capture: true });

createApp(App).mount("#app");
