import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { sectionHref } from "@/shell/navigation";
import type { Locale } from "@/state/snapshot";
import { passport, passportError } from "./model";

type Link = { checkpoint: { id: string; createdAt: number; name: string; description: string }; run: number | null };
export type SelectedCheckpoint = { id: string; name: string };
const messages = {
  en: { title: "TimeMachine checkpoints", none: "No checkpoints for this project", orphan: "A linked checkpoint is unavailable", open: "Open in AI TimeMachine", save: "Save links", saved: "Links saved", run: "Scheduler run" },
  ru: { title: "Контрольные точки TimeMachine", none: "У проекта нет контрольных точек", orphan: "Связанная контрольная точка недоступна", open: "Открыть в AI TimeMachine", save: "Сохранить связи", saved: "Связи сохранены", run: "Запуск Scheduler" },
};

export function CheckpointPicker({ project, locale, entry, onChange }: { project: string; locale: Locale; entry?: number; onChange?: (selection: SelectedCheckpoint[]) => void }) {
  const c = messages[locale];
  const [results, setResults] = useState<Link[]>();
  const [selected, setSelected] = useState<string[]>([]);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const draft = !!onChange;
  useEffect(() => {
    let active = true;
    void Promise.all([
      invoke<Link[]>("passport_checkpoints", { project }),
      draft ? Promise.resolve([]) : passport<string[]>(project, "checkpointLinks", { entry: entry ?? null }),
    ]).then(([links, ids]) => { if (active) { setResults(links); setSelected(ids); } },
      (reason: unknown) => { if (active) setError(passportError(locale, reason)); });
    return () => { active = false; };
  }, [project, locale, entry, draft]);
  function choose(id: string, checked: boolean) {
    const selection = checked ? [...selected, id] : selected.filter((item) => item !== id);
    setSelected(selection); setSaved(false);
    onChange?.((results ?? []).filter(({ checkpoint }) => selection.includes(checkpoint.id)).map(({ checkpoint }) => checkpoint));
  }
  const readonly = entry !== undefined;
  const shown = readonly ? (results ?? []).filter(({ checkpoint }) => selected.includes(checkpoint.id)) : results ?? [];
  return <fieldset className="passport-group scheduler-wide">
    <legend>{c.title}</legend>
    {results && !shown.length && !readonly && <p>{c.none}</p>}
    {results && selected.some((id) => !results.some(({ checkpoint }) => checkpoint.id === id)) && <p role="status">{c.orphan}</p>}
    <ul className="passport-checkpoints">{shown.map(({ checkpoint, run }) => <li className="passport-change" key={checkpoint.id}>
      {readonly ? <strong>{checkpoint.name}</strong> : <label><span><input type="checkbox" disabled={busy || (!selected.includes(checkpoint.id) && selected.length >= 24)}
        checked={selected.includes(checkpoint.id)} onChange={(e) => choose(checkpoint.id,e.target.checked)} /> {checkpoint.name}</span></label>}
      <p className="scheduler-meta">{new Date(checkpoint.createdAt).toLocaleString(locale)}{run ? ` · ${c.run} #${run}` : ""}</p>
      {checkpoint.description && <p>{checkpoint.description}</p>}
      <a className="underline" href={`${sectionHref("time-machine")}?${new URLSearchParams({ project, checkpoint: checkpoint.id })}`}>{c.open}</a>
    </li>)}</ul>
    {!readonly && !draft && results && <Button type="button" disabled={busy} onClick={() => {
      setBusy(true); setError(""); setSaved(false);
      void passport(project,"setCheckpoints",{checkpoints:selected.filter((id) => results.some(({checkpoint}) => checkpoint.id===id))})
        .then(() => setSaved(true),(reason:unknown) => setError(passportError(locale,reason))).finally(() => setBusy(false));
    }}>{c.save}</Button>}
    {saved && <p role="status">{c.saved}</p>}
    {error && <p role="alert" className="scheduler-error">{error}</p>}
  </fieldset>;
}
