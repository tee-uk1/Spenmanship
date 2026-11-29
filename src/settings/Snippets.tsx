import { useEffect, useState } from "react";
import { api, type Snippet } from "../api";
import { Button, Section, TextInput } from "./ui";

export function Snippets() {
  const [snippets, setSnippets] = useState<Snippet[]>([]);
  const [trigger, setTrigger] = useState("");
  const [body, setBody] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    api.snippets().then(setSnippets, (e) => setError(String(e)));
  }, []);

  const add = async () => {
    try {
      setSnippets(await api.addSnippet(trigger, body));
      setTrigger("");
      setBody("");
      setError("");
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <Section
      title="Snippets"
      hint={
        <>
          Say a short phrase on its own, and Spenmanship types the saved text instead. For example, dictate just{" "}
          <em>"my address"</em> to put in your full address.
        </>
      }
    >
      <form
        className="space-y-3"
        onSubmit={(e) => {
          e.preventDefault();
          add();
        }}
      >
        <TextInput label="When I say" value={trigger} onChange={setTrigger} placeholder="my address" />
        <label className="block">
          <span className="text-sm font-medium">Type this</span>
          <textarea
            rows={3}
            value={body}
            onChange={(e) => setBody(e.target.value)}
            placeholder={"1 High Street\nLeeds\nLS1 1AA"}
            className="mt-1 w-full rounded-lg border border-black/10 bg-white px-3 py-2 text-sm dark:border-white/15 dark:bg-[#16211f]"
          />
        </label>
        <Button kind="primary" type="submit" disabled={!trigger.trim() || !body.trim()}>
          Save snippet
        </Button>
      </form>
      {error && <p className="mt-2 text-sm text-red-700 dark:text-red-300">{error}</p>}

      {snippets.length === 0 ? (
        <p className="mt-5 text-sm text-black/60 dark:text-white/60">No snippets yet.</p>
      ) : (
        <ul className="mt-5 divide-y divide-black/5 dark:divide-white/10" aria-label="Snippets">
          {snippets.map((s) => (
            <li key={s.id} className="flex items-start justify-between gap-3 py-3">
              <div className="min-w-0">
                <p className="font-medium">"{s.trigger}"</p>
                <p className="mt-1 whitespace-pre-wrap text-sm text-black/60 dark:text-white/60">{s.body}</p>
              </div>
              <div className="flex shrink-0 gap-1">
                <Button
                  label={`Edit snippet ${s.trigger}`}
                  onClick={() => {
                    setTrigger(s.trigger);
                    setBody(s.body);
                  }}
                >
                  Edit
                </Button>
                <Button
                  kind="danger"
                  label={`Remove snippet ${s.trigger}`}
                  onClick={() => api.deleteSnippet(s.id).then(setSnippets, (e) => setError(String(e)))}
                >
                  Remove
                </Button>
              </div>
            </li>
          ))}
        </ul>
      )}
    </Section>
  );
}
