import { useEffect, useState } from "react";
import { Button } from "./ui";

/** Turn a browser key event into a shortcut string the Rust side understands. */
function shortcutFromEvent(e: KeyboardEvent): string | null {
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");

  const code = e.code;
  if (/^(Control|Shift|Alt|Meta|OS)(Left|Right)?$/.test(code)) return null; // modifier only so far
  let key: string | null = null;
  if (/^Key[A-Z]$/.test(code)) key = code.slice(3);
  else if (/^Digit[0-9]$/.test(code)) key = code.slice(5);
  else if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) key = code;
  else if (["Space", "Backquote", "Insert", "Home", "End", "PageUp", "PageDown", "Pause", "ScrollLock"].includes(code))
    key = code;
  if (!key) return null;
  // Plain letters/digits/space without a modifier would block normal typing.
  const isFKeyOrSpecial = /^F\d+$/.test(key) || ["Pause", "ScrollLock", "Insert"].includes(key);
  if (mods.length === 0 && !isFKeyOrSpecial) return null;
  return [...mods, key].join("+");
}

export function HotkeyField({
  value,
  onChange,
  name = "shortcut",
}: {
  value: string;
  onChange: (v: string) => void;
  /** What the shortcut is for, for screen readers ("dictation shortcut"). */
  name?: string;
}) {
  const [capturing, setCapturing] = useState(false);
  const [hint, setHint] = useState("");

  useEffect(() => {
    if (!capturing) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.key === "Escape") {
        setCapturing(false);
        return;
      }
      const s = shortcutFromEvent(e);
      if (s) {
        setCapturing(false);
        setHint("");
        onChange(s);
      } else {
        setHint("Add Ctrl, Alt or Shift, or use a function key such as F9.");
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [capturing, onChange]);

  return (
    <div>
      <div className="flex flex-wrap items-center gap-3">
        <kbd
          aria-live="polite"
          className={`rounded-lg border px-3 py-1.5 font-mono text-sm ${
            capturing ? "border-amber-500 bg-amber-50 dark:bg-amber-500/10" : "border-black/10 bg-black/5 dark:border-white/15 dark:bg-white/10"
          }`}
        >
          {capturing ? "Press your new shortcut…" : value.split("+").join(" + ")}
        </kbd>
        {capturing ? (
          <Button onClick={() => setCapturing(false)}>Cancel</Button>
        ) : (
          <Button label={`Change ${name}`} onClick={() => setCapturing(true)}>
            Change
          </Button>
        )}
      </div>
      {hint && <p className="mt-2 text-sm text-amber-700 dark:text-amber-300">{hint}</p>}
    </div>
  );
}
