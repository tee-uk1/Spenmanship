import { useEffect, useState } from "react";
import { api, type DictionaryWord, type LearnWords } from "../api";
import { Button, Section, Select, TextInput } from "./ui";

const LEARN_OPTIONS: { value: LearnWords; label: string }[] = [
  { value: "suggest", label: "Suggest words to add" },
  { value: "auto_add", label: "Add them automatically" },
  { value: "off", label: "Don't learn from my fixes" },
];

export function Dictionary({
  learn,
  onLearnChange,
}: {
  learn: LearnWords;
  onLearnChange: (l: LearnWords) => void;
}) {
  const [words, setWords] = useState<DictionaryWord[]>([]);
  const [phrase, setPhrase] = useState("");
  const [soundsLike, setSoundsLike] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    api.dictionary().then(setWords, (e) => setError(String(e)));
  }, []);

  const add = async () => {
    try {
      setWords(await api.addWord(phrase, soundsLike));
      setPhrase("");
      setSoundsLike("");
      setError("");
    } catch (e) {
      setError(String(e));
    }
  };

  const edit = (w: DictionaryWord) => {
    setPhrase(w.phrase);
    setSoundsLike(w.sounds_like);
  };

  return (
    <>
      <Section
        title="Dictionary"
        hint="Names, places, jargon and acronyms you use. Spenmanship listens out for them and always spells them your way."
      >
        <form
          className="grid gap-3 sm:grid-cols-[1fr_1fr_auto] sm:items-end"
          onSubmit={(e) => {
            e.preventDefault();
            add();
          }}
        >
          <TextInput
            label="Word or name"
            value={phrase}
            onChange={setPhrase}
            placeholder="Siobhan"
          />
          <TextInput
            label="Sounds like (optional)"
            value={soundsLike}
            onChange={setSoundsLike}
            placeholder="shivawn, shiv on"
          />
          <Button kind="primary" type="submit" disabled={!phrase.trim()}>
            Add
          </Button>
        </form>
        <p className="mt-1 text-xs text-black/50 dark:text-white/50">
          "Sounds like" is what Spenmanship wrongly writes instead. Separate
          several with commas.
        </p>
        {error && (
          <p className="mt-2 text-sm text-red-700 dark:text-red-300">{error}</p>
        )}

        {words.length === 0 ? (
          <p className="mt-5 text-sm text-black/60 dark:text-white/60">
            No words yet. Add anything Spenmanship gets wrong, such as a
            colleague's name or a product.
          </p>
        ) : (
          <ul
            className="mt-5 divide-y divide-black/5 dark:divide-white/10"
            aria-label="Dictionary words"
          >
            {words.map((w) => (
              <li
                key={w.id}
                className="flex items-center justify-between gap-3 py-2"
              >
                <div className="min-w-0">
                  <span className="font-medium">{w.phrase}</span>
                  {w.sounds_like && (
                    <span className="ml-2 text-sm text-black/50 dark:text-white/50">
                      heard as: {w.sounds_like}
                    </span>
                  )}
                </div>
                <div className="flex shrink-0 gap-1">
                  <Button label={`Edit ${w.phrase}`} onClick={() => edit(w)}>
                    Edit
                  </Button>
                  <Button
                    kind="danger"
                    label={`Remove ${w.phrase}`}
                    onClick={() =>
                      api
                        .deleteWord(w.id)
                        .then(setWords, (e) => setError(String(e)))
                    }
                  >
                    Remove
                  </Button>
                </div>
              </li>
            ))}
          </ul>
        )}
      </Section>
      <Section
        title="Learning from your fixes"
        hint={
          <>
            When Spenmanship gets a name wrong, fix the dictation in History (or
            choose <em>Fix last dictation</em> from the tray icon). It spots the
            names and terms you corrected.
          </>
        }
      >
        <Select
          label="When I fix a dictation"
          value={learn}
          options={LEARN_OPTIONS}
          onChange={onLearnChange}
        />
      </Section>
    </>
  );
}
