import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { formatBytes } from "@/lib/bytes";
import type { Locale } from "@/state/snapshot";
import {
  categories, defaultSpec, formats, passport, passportCopy, passportError, presets,
  type Approval, type Page, type Preview, type Spec, type View,
} from "./model";

export function ContextPreview({ preview, locale }: { preview: Preview; locale: Locale }) {
  const c = passportCopy[locale];
  if (preview.blocked) return <p role="alert" className="scheduler-error">{c.errors.passport_secret}</p>;
  return <div className="grid gap-2 min-w-0">
    <p>{formatBytes(preview.bytes, locale)} · {preview.tokensApprox.toLocaleString(locale)} {c.approx}</p>
    {preview.skipped > 0 && <p>{c.omitted}: {preview.skipped}</p>}
    <pre className="passport-preview" tabIndex={0} aria-label={c.preview}>{preview.content}</pre>
  </div>;
}

export function Builder({ project, view, locale, refresh, entry }: { project: string; view: View; locale: Locale; refresh: () => void; entry?: number }) {
  const c = passportCopy[locale];
  const [spec, setSpec] = useState<Spec>(() => entry ? { ...defaultSpec, ids: [entry] } : defaultSpec);
  const [presetKey, setPresetKey] = useState("standard");
  const [presetName, setPresetName] = useState("");
  const [preview, setPreview] = useState<Preview>();
  const [approved, setApproved] = useState(false);
  const [picks, setPicks] = useState<Page>();
  const [page, setPage] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const change = (patch: Partial<Spec>) => {
    setSpec((current) => ({ ...current, ...patch }));
    setPreview(undefined);
    setApproved(false);
  };
  async function perform(work: () => Promise<void>) {
    setError("");
    setNotice("");
    setBusy(true);
    try { await work(); }
    catch (reason) { setError(passportError(locale, reason)); }
    finally { setBusy(false); }
  }
  async function getEntries(index: number) {
    setPicks(await passport<Page>(project, "search", { query: "", category: "", state: "current", page: index }));
    setPage(index);
  }
  async function transfer(copy: boolean) {
    if (!preview || !approved) return;
    await perform(async () => {
      const approval: Approval = { spec, hash: preview.hash, confirm: approved };
      const file = await invoke<string | null>("passport_export", { project, approval, copy });
      if (copy) setNotice(c.copied);
      else if (file) setNotice(`${c.createdFile} · ${file}`);
    });
  }
  return <div className="scheduler-layout">
    <div className="scheduler-form">
      <label>{c.preset}<select value={presetKey} disabled={busy} onChange={(e) => {
        const key = e.target.value;
        const saved = view.presets.find(({ name }) => `custom:${name}` === key);
        setPresetKey(key);
        change(saved?.spec ?? { ...defaultSpec, preset: key as Spec["preset"], detail: key === "compact" ? "brief" : "complete" });
      }}>
        {presets.map((key) => <option value={key} key={key}>{c.presets[key]}</option>)}
        {view.presets.map(({ name }) => <option key={name} value={`custom:${name}`}>{name}</option>)}
      </select></label>
      <label>{c.detail}<select disabled={busy} value={spec.detail} onChange={(e) => change({ detail: e.target.value as Spec["detail"] })}>
        <option value="brief">{c.brief}</option><option value="complete">{c.complete}</option>
      </select></label>
      <label>{c.format}<select disabled={busy} value={spec.format} onChange={(e) => change({ format: e.target.value as Spec["format"] })}>
        {formats.map((key) => <option key={key} value={key}>{c.formats[key]}</option>)}
      </select></label>
      <label>{c.limit} ({formatBytes(spec.maxBytes, locale)})<input type="number" disabled={busy} min={256} max={48000} value={spec.maxBytes} onChange={(e) => change({ maxBytes: Number(e.target.value) })} /></label>
      <label className="scheduler-wide">{c.purpose}<input disabled={busy} value={spec.purpose} maxLength={160} onChange={(e) => change({ purpose: e.target.value })} /></label>
    </div>
    <fieldset className="passport-group">
      <legend>{c.category}</legend>
      <div className="passport-options">{categories.map((category) => <label key={category}><input type="checkbox" disabled={busy} checked={spec.categories.includes(category)}
        onChange={(e) => change({ categories: e.target.checked ? [...spec.categories, category] : spec.categories.filter((value) => value !== category) })} /> {c.categories[category]}</label>)}</div>
    </fieldset>
    <div className="scheduler-actions">
      <Button type="button" disabled={busy} onClick={() => picks ? setPicks(undefined) : void perform(() => getEntries(0))}>{picks ? c.close : c.selectEntries}</Button>
      <Button type="button" variant="default" disabled={busy || spec.maxBytes < 256 || spec.maxBytes > 48000} onClick={() => void perform(async () => {
        setPreview(undefined); setApproved(false);
        setPreview(await passport<Preview>(project, "build", { spec }));
      })}>{c.preview}</Button>
    </div>
    {picks && <div className="scheduler-layout">
      <div className="passport-options">{picks.records.filter((record) => record.share && record.sensitivity === "shareable").map((record) => {
        if (record.id === null) return null;
        const id = record.id;
        return <label key={id}><input type="checkbox" disabled={busy} checked={spec.ids.includes(id)}
          onChange={(e) => change({ ids: e.target.checked ? [...spec.ids, id] : spec.ids.filter((value) => value !== id) })} /> {record.title}</label>;
      })}</div>
      <div className="scheduler-actions">
        <Button type="button" disabled={busy || page === 0} onClick={() => void perform(() => getEntries(page - 1))}>{c.prev}</Button>
        <Button type="button" disabled={busy || !picks.more} onClick={() => void perform(() => getEntries(page + 1))}>{c.next}</Button>
      </div>
    </div>}
    {preview && <ContextPreview preview={preview} locale={locale} />}
    {preview && !preview.blocked && <>
      <label><input type="checkbox" disabled={busy} checked={approved} onChange={(e) => setApproved(e.target.checked)} /> {c.approve}</label>
      <div className="scheduler-actions">
        <Button type="button" disabled={busy || !approved} onClick={() => void transfer(true)}>{c.copy}</Button>
        <Button type="button" disabled={busy || !approved} onClick={() => void transfer(false)}>{c.saveFile}</Button>
      </div>
    </>}
    <div className="scheduler-actions">
      <label>{c.presetName} <input value={presetName} maxLength={30} onChange={(e) => setPresetName(e.target.value)} /></label>
      <Button type="button" disabled={busy || !presetName.trim()} onClick={() => void perform(async () => {
        await passport(project, "savePreset", { name: presetName.trim(), spec });
        setPresetKey(`custom:${presetName.trim()}`); refresh(); setNotice(c.saved);
      })}>{c.savePreset}</Button>
      {presetKey.startsWith("custom:") && <Button type="button" disabled={busy} onClick={() => void perform(async () => {
        await passport(project, "deletePreset", { name: presetKey.slice(7) });
        setPresetKey("standard"); change(defaultSpec); refresh();
      })}>{c.deletePreset}</Button>}
    </div>
    {error && <p role="alert" className="scheduler-error">{error}</p>}
    {notice && <p role="status">{notice}</p>}
  </div>;
}
