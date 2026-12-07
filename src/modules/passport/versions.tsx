import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { formatBytes } from "@/lib/bytes";
import type { Locale } from "@/state/snapshot";
import { passport, passportError } from "./model";

export type ContextVersion = { id: number; preset: string; created: number; bytes: number; tokensApprox: number };
type Version = ContextVersion & { format: string; hash: string; linked: boolean };
type Snapshot = { version: Version; content: string; redacted: boolean };
export type Delta = {
  bytes: number; tokens: number; header: [string, string] | null;
  changes: { id: number; kind: "added" | "changed" | "removed" | "sensitivity"; title: string; category: string; before: string; after: string }[];
};

const words = {
  en: { history: "Context history", compare: "Compare versions", none: "No approved versions", linked: "Linked to a Scheduler task", remove: "Delete version",
    confirm: "Delete this approved version from local history?", view: "View version", old: "Previous", next: "New", changed: "Changed", added: "Added", removed: "Removed",
    sensitivity: "Sharing revoked or sensitivity changed", hidden: "Historical text withheld after a sensitivity change.", size: "Size change",
    tokens: "Estimated token change", fields: "Project context", instructions: "Instructions", same: "No changes in the reviewed content.", approved: "Approved" },
  ru: { history: "История контекста", compare: "Сравнить версии", none: "Утверждённых версий пока нет", linked: "Связано с заданием Scheduler", remove: "Удалить версию",
    confirm: "Удалить утверждённую версию из локальной истории?", view: "Просмотреть версию", old: "Было", next: "Стало", changed: "Изменено", added: "Добавлено", removed: "Удалено",
    sensitivity: "Доступ отозван или изменилась чувствительность", hidden: "Исторический текст скрыт после изменения чувствительности.", size: "Изменение размера",
    tokens: "Изменение оценки токенов", fields: "Контекст проекта", instructions: "Инструкции", same: "В утверждаемом содержимом изменений нет.", approved: "Утверждено" },
};

export const historyLabel = (locale: Locale) => words[locale].history;
export const compareLabel = (locale: Locale) => words[locale].compare;
export const versionLabel = (version: ContextVersion, locale: Locale) =>
  `#${version.id} · ${words[locale].approved} ${new Date(version.created * 1000).toLocaleString(locale)} · ${formatBytes(version.bytes, locale)} · ≈ ${version.tokensApprox.toLocaleString(locale)}`;

function Pair({ values, locale }: { values: [string, string]; locale: Locale }) {
  return <div className="passport-details">
    {(["old", "next"] as const).map((part, index) => <section key={part}>
      <h3>{words[locale][part]}</h3>
      <pre className="passport-preview" tabIndex={0}>{values[index] || "—"}</pre>
    </section>)}
  </div>;
}

export function ContextDelta({ value, locale }: { value: Delta; locale: Locale }) {
  const c = words[locale];
  const [page,setPage]=useState(0);
  const [kind,setKind]=useState<Delta["changes"][number]["kind"] | "">("");
  const groups=["added","changed","removed","sensitivity"] as const;
  const visible=value.changes.filter((change)=>!kind||change.kind===kind);
  const sign = (value: number) => value > 0 ? "+" : value < 0 ? "−" : "";
  return <div className="scheduler-layout">
    <p>{c.size} {sign(value.bytes)}{formatBytes(Math.abs(value.bytes), locale)} · {c.tokens} {sign(value.tokens)}{Math.abs(value.tokens).toLocaleString(locale)}</p>
    {!value.header && !value.changes.length && <p>{c.same}</p>}
    {value.header && <details><summary>{c.fields}</summary><Pair values={value.header} locale={locale} /></details>}
    {!!value.changes.length && <div className="scheduler-actions">
      {groups.map((group)=>{
        const count=value.changes.filter((item)=>item.kind===group).length;
        return count ? <Button type="button" key={group} aria-pressed={kind===group} variant={kind===group?"default":"ghost"}
          onClick={()=>{setKind(kind===group?"":group);setPage(0);}}>{c[group]} · {count}</Button> : null;
      })}
    </div>}
    <ul>{visible.slice(page*8,(page+1)*8).map((change) => <li className="passport-change" key={change.id}>
      <details>
        <summary>{c[change.kind]}{change.category === "instructions" ? ` · ${c.instructions}` : ""}{change.title ? ` · ${change.title}` : ""}</summary>
        {change.kind === "sensitivity" ? <p>{c.hidden}</p> : <Pair values={[change.before, change.after]} locale={locale} />}
      </details>
    </li>)}</ul>
    {visible.length>8 && <div className="scheduler-actions">
      <Button type="button" disabled={!page} onClick={()=>setPage(page-1)}>{locale==="ru"?"Назад":"Previous"}</Button>
      <span>{page+1} / {Math.ceil(visible.length/8)}</span>
      <Button type="button" disabled={(page+1)*8>=visible.length} onClick={()=>setPage(page+1)}>{locale==="ru"?"Далее":"Next"}</Button>
    </div>}
  </div>;
}

export function VersionHistory({ project, locale, initial }: { project: string; locale: Locale; initial?: number }) {
  const c = words[locale];
  const [versions, setVersions] = useState<Version[]>([]);
  const [left, setLeft] = useState(initial ?? 0);
  const [right, setRight] = useState(0);
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [delta, setDelta] = useState<Delta>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    let active = true;
    void passport<Version[]>(project, "versions").then((value) => {
      if (!active) return;
      setVersions(value);
      setLeft(value.some(({ id }) => id === initial) ? initial! : value[1]?.id ?? value[0]?.id ?? 0);
      setRight(value.find(({ id }) => id !== initial)?.id ?? 0);
    }, (reason: unknown) => { if (active) setError(passportError(locale, reason)); });
    return () => { active = false; };
  }, [project, locale, initial]);
  async function perform(task: () => Promise<void>) {
    setSnapshot(undefined); setDelta(undefined); setError(""); setBusy(true);
    try { await task(); } catch (reason) { setError(passportError(locale, reason)); } finally { setBusy(false); }
  }
  const selected = versions.find(({ id }) => id === left);
  return <div className="scheduler-layout">
    {error && <p role="alert" className="scheduler-error">{error}</p>}
    {!versions.length && <p>{c.none}</p>}
    {!!versions.length && <>
      <div className="scheduler-form">{([["old", left, setLeft], ["next", right, setRight]] as const).map(([field, value, set]) =>
        <label key={field}>{c[field]}<select value={value} disabled={busy} onChange={(e) => { set(Number(e.target.value)); setSnapshot(undefined); setDelta(undefined); }}>
          <option value={0}>—</option>
          {versions.map((version) => <option key={version.id} value={version.id}>{versionLabel(version, locale)} · {version.preset} · {version.format}</option>)}
        </select></label>)}</div>
      {selected && <p className="scheduler-meta">SHA-256 <code className="break-all">{selected.hash}</code>{selected.linked && ` · ${c.linked}`}</p>}
      <div className="scheduler-actions">
        <Button type="button" disabled={!selected || busy} onClick={() => void perform(async () => setSnapshot(await passport<Snapshot>(project, "version", { id: left })))}>{c.view}</Button>
        <Button type="button" disabled={!left || !right || left === right || busy} onClick={() => void perform(async () => setDelta(await passport<Delta>(project, "compareVersions", { id: left, right })))}>{c.compare}</Button>
        <Button type="button" variant="ghost" disabled={!selected || selected.linked || busy} onClick={() => {
          if (window.confirm(c.confirm)) void perform(async () => {
            await passport(project, "deleteVersion", { id: left, confirm: true });
            const remaining = await passport<Version[]>(project, "versions");
            setVersions(remaining); setLeft(remaining[0]?.id ?? 0);
            if (right === left) setRight(remaining[1]?.id ?? 0);
          });
        }}>{c.remove}</Button>
      </div>
    </>}
    {snapshot && (snapshot.redacted ? <p role="status">{c.hidden}</p> : <pre className="passport-preview" tabIndex={0}>{snapshot.content}</pre>)}
    {delta && <ContextDelta value={delta} locale={locale} />}
  </div>;
}
