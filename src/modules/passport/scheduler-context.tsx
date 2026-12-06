import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import type { Locale } from "@/state/snapshot";
import { ContextPreview } from "./builder";
import { defaultSpec, passport, passportCopy, passportError, presets, type Approval, type Preview, type Spec, type View } from "./model";

export function SchedulerContext({ locale, project, attached, enabled, changeEnabled, approve }: {
  locale: Locale; project: string; attached: boolean; enabled: boolean;
  changeEnabled: (enabled: boolean) => void; approve: (approval: Approval | undefined) => void;
}) {
  const c = passportCopy[locale];
  const [view, setView] = useState<View | null>();
  const [preset, setPreset] = useState("standard");
  const [preview, setPreview] = useState<{ value: Preview; spec: Spec }>();
  const [checked, setChecked] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    if (!project || !enabled) return;
    let active = true;
    void passport<View | null>(project, "view").then((value) => { if (active) setView(value); },
      (reason: unknown) => { if (active) setError(passportError(locale, reason)); });
    return () => { active = false; };
  }, [project, enabled, locale]);
  function clear() { setPreview(undefined); setChecked(false); approve(undefined); }
  async function review() {
    clear(); setBusy(true); setError("");
    try {
      const saved = view?.presets.find(({ name }) => `custom:${name}` === preset)?.spec;
      const spec: Spec = { ...(saved ?? { ...defaultSpec, preset: preset as Spec["preset"], detail: preset === "compact" ? "brief" : "complete" }), format: "codex" };
      setPreview({ spec, value: await passport<Preview>(project, "build", { spec }) });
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
          {presets.map((key) => <option value={key} key={key}>{c.presets[key]}</option>)}
          {view.presets.map(({ name }) => <option key={name} value={`custom:${name}`}>{name}</option>)}
        </select></label>
        <Button type="button" disabled={busy} onClick={() => void review()}>{c.preview}</Button>
      </div>}
      {preview && <ContextPreview preview={preview.value} locale={locale} />}
      {preview && !preview.value.blocked && <label><span><input type="checkbox" checked={checked} onChange={(e) => {
        setChecked(e.target.checked);
        approve(e.target.checked ? { spec: preview.spec, hash: preview.value.hash, confirm: true } : undefined);
      }} /> {c.sendCodex}</span></label>}
      {error && <p role="alert" className="scheduler-error">{error}</p>}
    </>}
  </fieldset>;
}
