const KEY_ALIASES: Record<string, string[]> = {
  escape: ["escape", "esc"],
  arrowdown: ["arrowdown", "down"],
  arrowup: ["arrowup", "up"],
  arrowleft: ["arrowleft", "left"],
  arrowright: ["arrowright", "right"],
  enter: ["enter", "return"],
  tab: ["tab"],
  space: [" ", "space", "spacebar"],
  comma: [",", "comma"],
  period: [".", "period"],
  slash: ["/", "slash"],
  backslash: ["\\", "backslash"],
  backquote: ["`", "backquote"],
  minus: ["-", "minus"],
  equal: ["=", "equal"],
};

const DISPLAY: Record<string, string> = {
  escape: "Esc",
  arrowdown: "↓",
  arrowup: "↑",
  arrowleft: "←",
  arrowright: "→",
  enter: "↵",
  tab: "Tab",
  space: "Space",
  comma: ",",
  period: ".",
};

export function matchesShortcut(event: KeyboardEvent, combo: string): boolean {
  if (!combo) return false;
  const parts = combo
    .split("+")
    .map((part) => part.trim().toLowerCase())
    .filter(Boolean);
  if (parts.length === 0) return false;

  const key = parts[parts.length - 1];
  const ctrl = parts.includes("ctrl") || parts.includes("control");
  const alt = parts.includes("alt");
  const shift = parts.includes("shift");
  const meta = parts.includes("meta") || parts.includes("win") || parts.includes("super");

  if (
    event.ctrlKey !== ctrl ||
    event.altKey !== alt ||
    event.shiftKey !== shift ||
    event.metaKey !== meta
  ) {
    return false;
  }

  const eventKey = event.key.toLowerCase();
  const candidates = KEY_ALIASES[key] ?? [key];
  return candidates.some((candidate) => candidate === eventKey);
}

const MODIFIER_KEYS = new Set([
  "Control",
  "Shift",
  "Alt",
  "Meta",
  "CapsLock",
  "Dead",
  "Process",
]);

let recording = false;

export function setRecording(value: boolean): void {
  recording = value;
}

export function isRecording(): boolean {
  return recording;
}

function keyName(event: KeyboardEvent): string | null {
  const key = event.key;
  if (key.length === 1) {
    if (key === " ") return "Space";
    return key.toUpperCase();
  }
  switch (key) {
    case "Escape":
      return "Escape";
    case "Enter":
      return "Enter";
    case "Tab":
      return "Tab";
    case "ArrowUp":
    case "ArrowDown":
    case "ArrowLeft":
    case "ArrowRight":
      return key;
    case ",":
      return ",";
    default:
      if (/^F\d{1,2}$/.test(key)) return key;
      return null;
  }
}

/** Turns a keydown into a shortcut string, or null for modifier-only presses. */
export function shortcutFromEvent(
  event: KeyboardEvent,
  requireModifier: boolean,
): string | null {
  if (MODIFIER_KEYS.has(event.key)) return null;
  const key = keyName(event);
  if (!key) return null;

  const parts: string[] = [];
  if (event.ctrlKey) parts.push("Ctrl");
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  if (event.metaKey) parts.push("Meta");

  if (requireModifier && parts.length === 0) return null;
  if (parts.length === 0) return key;
  return `${parts.join("+")}+${key}`;
}

export function shortcutLabel(combo: string): string {
  if (!combo) return "";
  return combo
    .split("+")
    .map((part) => {
      const lower = part.trim().toLowerCase();
      return DISPLAY[lower] ?? (part.length === 1 ? part.toUpperCase() : part);
    })
    .join("+");
}
