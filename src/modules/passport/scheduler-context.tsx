import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import type { Locale } from "@/state/snapshot";
import { ContextPreview } from "./builder";
import { defaultSpec, passport, passportCopy, passportError, presets, type Approval, type Preview, type Spec, type View } from "./model";
import { ContextDelta, type Delta } from "./versions";

export function SchedulerContext({ locale, project, attached, enabled, changeEnabled, approve, version, accepted, suggested }: {
  locale: Locale; project: string; attached: boolean; enabled: boolean;
  changeEnabled: (enabled: boolean) => void; approve: (approval: Approval | undefined) => void;
  version?: number; accepted: boolean;
  suggested?: Spec;
}) {
  const c = passportCopy[locale];
  const [view, setView] = useState<View | null>();
  const [preset, setPreset] = useState(suggested ? "suggested" : "standard");
  const [preview, setPreview] = useState<{ value: Preview; spec: Spec }>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [delta, setDelta] = useState<Delta>();
  useEffect(() => {
    if (!project || !enabled) return;
    let active = true;
    void passport<View | null>(project, "view").then((value) => { if (active) setView(value); },
      (reason: unknown) => { if (active) setError(passportError(locale, reason)); });
    return () => { active = false; };
  }, [project, enabled, locale]);
  function clear() { setPreview(undefined); setDelta(undefined); approve(undefined); }
  async function review() {
    clear(); setBusy(true); setError("");
    try {
      const saved = preset==="suggested" ? suggested : view?.presets.find(({ name }) => `custom:${name}` === preset)?.spec;
      const spec: Spec = { ...(saved ?? { ...defaultSpec, preset: preset as Spec["preset"], detail: preset === "compact" ? "brief" : "complete" }), format: "codex" };
      const value = await passport<Preview>(project, "build", { spec });
      if (version && !value.blocked) setDelta(await passport<Delta>(project,"compare",{id:version,spec,hash:value.hash}));
      setPreview({ spec, value });
    } catch (reason) { setError(passportError(locale, reason)); }
    finally { setBusy(false); }
  }
  return <fieldset className="scheduler-wide passport-group scheduler-layout">
    <legend>AI Passport</legend>
    <label><span><input type="checkbox" disabled={!project || busy} checked={enabled} onChange={(e) => { clear(); changeEnabled(e.target.checked); }} /> {c.attach}</span></label>
    {!enabled && attached && <p>{c.detach}</p>}
    {enabled && <>
      {(view === null || view?.archived) && <p role="status">{c.errors.passport_missing}</p>}
      {view && !view.archived && <div className="scheduler-actions">
        <label>{c.preset}<select value={preset} disabled={busy} onChange={(e) => { clear(); setPreset(e.target.value); }}>
          {suggested && <option value="suggested">{locale==="ru" ? "Предложен AI Passport" : "Suggested by AI Passport"}</option>}
          {presets.map((key) => <option value={key} key={key}>{c.presets[key]}</option>)}
          {view.presets.map(({ name }) => <option key={name} value={`custom:${name}`}>{name}</option>)}
        </select></label>
        <Button type="button" disabled={busy} onClick={() => void review()}>{c.preview}</Button>
      </div>}
      {delta && <ContextDelta value={delta} locale={locale} />}
      {preview && <ContextPreview preview={preview.value} locale={locale} />}
      {preview && !preview.value.blocked && <label><span><input type="checkbox" checked={accepted} onChange={(e) => {
        approve(e.target.checked ? { spec: preview.spec, hash: preview.value.hash, confirm: true } : undefined);
      }} /> {c.sendCodex}</span></label>}
      {preview && <div className="scheduler-actions">
        <Button type="button" variant="ghost" onClick={clear}>{locale==="ru" ? "Отказаться" : "Decline"}</Button>
        <a className="underline" href={`#/passport?${new URLSearchParams({project,edit:"1"})}`}>{locale==="ru" ? "Редактор контекста" : "Context editor"}</a>
      </div>}
      {error && <p role="alert" className="scheduler-error">{error}</p>}
    </>}
  </fieldset>;
}
