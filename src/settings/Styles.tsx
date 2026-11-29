import { useEffect, useState } from "react";
import { api, type AppStyle, type Settings, type Style } from "../api";
import { Button, Section, Toggle } from "./ui";

export const STYLE_OPTIONS: { value: Style; label: string; description: string }[] = [
  { value: "normal", label: "Normal", description: "The usual tidy-up." },
  { value: "casual", label: "Casual", description: "No full stop at the end of a one-line message." },
  { value: "formal", label: "Formal", description: 'Writes out short forms: "don\'t" becomes "do not".' },
  { value: "raw", label: "Raw", description: "Exactly your words: no AI rewrite and no email layout." },
];

const selectCls =
  "rounded-lg border border-black/10 bg-white px-2 py-1.5 text-sm dark:border-white/15 dark:bg-[#16211f]";

function StyleSelect({ value, onChange, label }: { value: Style; onChange: (s: Style) => void; label: string }) {
  return (
    <select aria-label={label} className={selectCls} value={value} onChange={(e) => onChange(e.target.value as Style)}>
      {STYLE_OPTIONS.map((o) => (
        <option key={o.value} value={o.value}>
          {o.label}
        </option>
      ))}
    </select>
  );
}

export function Styles({ settings, update }: { settings: Settings; update: (p: Partial<Settings>) => void }) {
  const [app, setApp] = useState("");
  const [style, setStyle] = useState<Style>("casual");
  const [recent, setRecent] = useState<string[]>([]);
  const rules = settings.app_styles;

  useEffect(() => {
    api.recentApps().then(setRecent, () => setRecent([]));
  }, []);

  const setRules = (app_styles: AppStyle[]) => update({ app_styles });
  const add = () => {
    const name = app.trim();
    if (!name) return;
    const others = rules.filter((r) => r.app.toLowerCase() !== name.toLowerCase());
    setRules([{ app: name, style }, ...others]);
    setApp("");
  };

  return (
    <>
      <Section
        title="Styles"
        hint="Spenmanship can write differently depending on the app you're dictating into."
      >
        <Toggle
          label="Use a style for each app"
          description="Off: every app gets the normal tidy-up."
          checked={settings.app_styles_on}
          onChange={(app_styles_on) => update({ app_styles_on })}
        />
        <dl className="mt-3 grid gap-x-4 gap-y-1 text-sm sm:grid-cols-[auto_1fr]">
          {STYLE_OPTIONS.map((o) => (
            <div key={o.value} className="contents">
              <dt className="font-medium">{o.label}</dt>
              <dd className="text-black/60 dark:text-white/60">{o.description}</dd>
            </div>
          ))}
        </dl>
      </Section>

      {settings.app_styles_on && (
        <Section
          title="Apps"
          hint={
            <>
              Type a program name such as <em>slack.exe</em>, or words in a window's title such as <em>Gmail</em> for
              websites. Apps not listed get the normal style.
            </>
          }
        >
          <form
            className="flex flex-wrap items-end gap-2"
            onSubmit={(e) => {
              e.preventDefault();
              add();
            }}
          >
            <label className="block min-w-48 flex-1">
              <span className="text-sm font-medium">App</span>
              <input
                type="text"
                list="recent-apps"
                value={app}
                onChange={(e) => setApp(e.target.value)}
                placeholder="slack.exe or Gmail"
                className="mt-1 w-full rounded-lg border border-black/10 bg-white px-3 py-1.5 text-sm dark:border-white/15 dark:bg-[#16211f]"
              />
              <datalist id="recent-apps">
                {recent.map((r) => (
                  <option key={r} value={r} />
                ))}
              </datalist>
            </label>
            <StyleSelect label="Style for the new app" value={style} onChange={setStyle} />
            <Button kind="primary" type="submit" disabled={!app.trim()}>
              Add
            </Button>
          </form>
          {recent.length > 0 && (
            <p className="mt-1 text-xs text-black/50 dark:text-white/50">
              Apps you've dictated into recently are suggested as you type.
            </p>
          )}

          <ul className="mt-4 divide-y divide-black/5 dark:divide-white/10" aria-label="App styles">
            {rules.map((r, i) => (
              <li key={r.app} className="flex items-center justify-between gap-3 py-2">
                <span className="min-w-0 truncate text-sm font-medium">{r.app}</span>
                <span className="flex shrink-0 items-center gap-1">
                  <StyleSelect
                    label={`Style for ${r.app}`}
                    value={r.style}
                    onChange={(s) => setRules(rules.map((x, j) => (j === i ? { ...x, style: s } : x)))}
                  />
                  <Button
                    kind="danger"
                    label={`Remove ${r.app}`}
                    onClick={() => setRules(rules.filter((_, j) => j !== i))}
                  >
                    Remove
                  </Button>
                </span>
              </li>
            ))}
          </ul>
          <div className="mt-3">
            <Button onClick={() => api.defaultAppStyles().then(setRules)}>Reset to the standard list</Button>
          </div>
        </Section>
      )}
    </>
  );
}
