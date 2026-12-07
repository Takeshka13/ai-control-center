import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { CalendarClock } from "lucide-react";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import { emptyEntry, passport, passportCopy, passportError, type Spec } from "@/modules/passport/model";
import { clearSchedulerDraft, pendingSchedulerDraft, smartCopy } from "@/modules/passport/smart-model";
import { SchedulerContext } from "@/modules/passport/scheduler-context";
import { compareLabel, versionLabel } from "@/modules/passport/versions";
import { sectionHref } from "@/shell/navigation";
import type { Locale } from "@/state/snapshot";
import { schedulerCopy } from "./copy";
import { ComparisonSummary, NightAutomation } from "./night";
import { localDateTime, statuses, type Input, type Job, type JobStatus, type Settings, type Summary, type View } from "./types";

type Project = { id: string; name: string; available: boolean };
type Copy = (typeof schedulerCopy)[Locale];
const event = "acc://scheduler/summary";
const request = (op: string, args: Record<string, unknown> = {}) =>
  invoke<View>("ai_scheduler", { action: { op, ...args } });
const initial: Input = {
  name: "", description: "", prompt: "", project: "", tool: "codex", priority: 1,
  scheduledAt: null, queueOrder: 0, dependency: null, automatic: false, checkpoint: true,
  retries: 0, timeoutMinutes: 10,
  access: "readOnly", consentWrite: false,
};
const editable = new Set<JobStatus>(["draft", "queued", "scheduled", "waitingForQuota", "paused", "requiresConfirmation"]);
const counts = ["queued", "running", "completed", "failed"] as const;
const showDate = (at: number, locale: Locale) => new Date(at).toLocaleString(locale, { dateStyle: "medium", timeStyle: "short" });

function errorText(c: Copy, key: unknown) {
  return typeof key === "string" && Object.hasOwn(c.errors, key)
    ? c.errors[key as keyof Copy["errors"]] : c.errors.internal;
}

export function SchedulerSummary({ locale }: { locale: Locale }) {
  const c = schedulerCopy[locale];
  const [summary, setSummary] = useState<Summary>();
  const [next, setNext] = useState<{name: string; at: number} | null>(null);
  useEffect(() => {
    let active = true;
    let changed = false;
    const refreshNext = () => { void invoke<{name:string;at:number} | null>("scheduler_next").then((value) => {
      if (active) setNext(value);
    }).catch(() => undefined); };
    const subscription = listen<Summary>(event, ({ payload }) => {
      changed = true;
      if (active) setSummary(payload);
      refreshNext();
    });
    void subscription.then(() => invoke<Summary>("scheduler_summary")).then((value) => {
      if (active && !changed) setSummary(value);
    }).catch(() => undefined);
    refreshNext();
    return () => { active = false; void subscription.then((unlisten) => unlisten()).catch(() => undefined); };
  }, []);
  return (
    <Panel className="scheduler-panel">
      <h2 className="flex items-center gap-2"><CalendarClock size={17} aria-hidden="true" /><a href={sectionHref("scheduler")}>{c.heading}</a></h2>
      <p>{c.modes[summary?.status ?? "unavailable"]}</p>
      {summary && <dl className="scheduler-tallies">{counts.map((key) => (
        <div key={key}><dt>{c.totals[key]}</dt><dd>{summary[key]}</dd></div>
      ))}</dl>}
      {next && <p>{locale === "ru" ? "Следующее задание" : "Next scheduled task"} · {next.name} · {showDate(next.at, locale)}</p>}
    </Panel>
  );
}

export function SchedulerPage({ locale }: { locale: Locale }) {
  const c = schedulerCopy[locale];
  const pc = passportCopy[locale];
  const [view, setView] = useState<View>();
  const [projects, setProjects] = useState<Project[]>([]);
  const [error, setError] = useState<unknown>();
  const [busy, setBusy] = useState(false);
  const [tab, setTab] = useState<"queue" | "calendar" | "history">("queue");
  const [filter, setFilter] = useState<JobStatus | "">("");
  const [query, setQuery] = useState("");
  const [month, setMonth] = useState(() => localDateTime(Date.now()).slice(0, 7));
  const [editor, setEditor] = useState<{ id?: number; input: Input; date: string; attach: boolean; attached: boolean; suggested?: Spec } | undefined>(() => {
    if (!new URLSearchParams(location.hash.split("?")[1]).has("passportDraft")) return undefined;
    const prepared=pendingSchedulerDraft();
    return prepared && { input:{...initial,name:prepared.goal.slice(0,40),project:prepared.project,prompt:prepared.goal},
      date:"",attach:true,attached:false,suggested:prepared.spec };
  });
  const [memoryNotice, setMemoryNotice] = useState<{ id: number; text: string; failed: boolean }>();
  const [resultDraft,setResultDraft]=useState<{id:number;title:string;body:string}>();
  const requestId = useRef(0);
  const committing = useRef(false);
  const nameInput = useRef<HTMLInputElement>(null);
  useEffect(() => { clearSchedulerDraft(); }, []);
  useEffect(() => {
    const target = () => {
      const id = Number(new URLSearchParams(location.hash.split("?")[1]).get("job"));
      if (id > 0) document.getElementById(`scheduler-job-${id}`)?.focus({ preventScroll: false });
    };
    const showJob = () => {
      if (!new URLSearchParams(location.hash.split("?")[1]).has("job")) return;
      setTab("queue");
      setFilter("");
      setQuery("");
      window.requestAnimationFrame(target);
    };
    target();
    window.addEventListener("hashchange", showJob);
    return () => window.removeEventListener("hashchange", showJob);
  }, [view?.jobs.length]);

  useEffect(() => {
    let active = true;
    const refresh = () => {
      if (committing.current) return;
      const version = ++requestId.current;
      void request("view").then((value) => {
        if (active && version === requestId.current) setView(value);
      }, (reason: unknown) => {
        if (active && version === requestId.current) setError(reason);
      });
    };
    refresh();
    const interval = window.setInterval(refresh, 4000);
    const subscription = listen(event, refresh);
    const projectTimer = window.setInterval(loadProjects, 4000);
    loadProjects();
    function loadProjects() {
      void invoke<Project[]>("time_machine", { action: { op: "projects" } }).then((value) => {
        if (active) setProjects(value.filter((project) => project.available));
      }).catch(() => undefined);
    }
    return () => {
      active = false;
      clearInterval(interval);
      clearInterval(projectTimer);
      void subscription.then((unlisten) => unlisten()).catch(() => undefined);
    };
  }, []);

  async function mutate(op: string, args: Record<string, unknown>, after?: () => void) {
    if (committing.current) return;
    committing.current = true;
    ++requestId.current;
    setBusy(true);
    setError(undefined);
    try {
      setView(await request(op, args));
      after?.();
    } catch (reason) {
      setError(reason);
    } finally {
      committing.current = false;
      setBusy(false);
    }
  }

  function edit(job?: Job) {
    setEditor({ id: job?.id, input: job ? { ...job, consentWrite: false } : initial, date: job?.scheduledAt ? localDateTime(job.scheduledAt) : "", attach: !!job?.passportAttached, attached: !!job?.passportAttached });
    window.requestAnimationFrame(() => nameInput.current?.focus());
  }

  function field<K extends keyof Input>(key: K, value: Input[K]) {
    setEditor((current) => current && ({ ...current, input: { ...current.input, passport: undefined, [key]: value } }));
  }

  function save(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (!editor || (editor.attach && !editor.input.passport)) return;
    const submitter = (e.nativeEvent as SubmitEvent).submitter;
    const draft = submitter?.getAttribute("value") === "draft";
    void mutate("save", { id: editor.id, draft, input: { ...editor.input, detachPassport: editor.attached && !editor.attach, scheduledAt: editor.date ? new Date(editor.date).getTime() : null } }, () => setEditor(undefined));
  }

  function run(job: Job) {
    const retry = job.status === "failed" || job.status === "interrupted";
    const write = job.access === "workspaceWrite";
    if (!window.confirm(write ? c.confirmWrite : retry ? c.confirmRetry : c.confirmRun)) return;
    const unknown = view?.quotaState === "unknown";
    if (unknown && !window.confirm(c.confirmUnknown)) return;
    void mutate("run", { id: job.id, confirmUnknown: unknown, confirmWrite: write });
  }

  const filtered = view?.jobs.filter((job) => (!filter || job.status === filter) && job.name.toLocaleLowerCase(locale).includes(query.toLocaleLowerCase(locale))) ?? [];
  const dates = new Map<string, Job[]>();
  if (tab === "calendar") {
    for (const job of filtered) {
      if (!job.scheduledAt) continue;
      const date = localDateTime(job.scheduledAt).slice(0, 10);
      if (!date.startsWith(month)) continue;
      dates.set(date, [...(dates.get(date) ?? []), job]);
    }
  }

  function row(job: Job) {
    const canEdit = editable.has(job.status) || (job.passportChanged && (job.status === "failed" || job.status === "interrupted"));
    const retry = job.status === "failed" || job.status === "interrupted";
    const project = projects.find(({ id }) => id === job.project);
    const dependency = view?.jobs.find(({ id }) => id === job.dependency);
    return <li key={job.id} id={`scheduler-job-${job.id}`} tabIndex={-1} className="scheduler-row">
      <div>
        <strong>{job.name}</strong>
        <span className="scheduler-meta">{c.statuses[job.status]} · {project?.name ?? c.project} · {c.priorities[job.priority]} · {c[job.access]}{job.scheduledAt ? ` · ${showDate(job.scheduledAt, locale)}` : ""}</span>
        {dependency && <span className="scheduler-meta">{c.dependency} «{dependency.name}»</span>}
        {job.description && <p>{job.description}</p>}
        {job.passportAttached && <p className="scheduler-meta">{job.passportChanged ? pc.staleAttachment : pc.attached}</p>}
        {job.contextVersion && <p className="scheduler-meta">AI Passport {versionLabel(job.contextVersion,locale)} · <a className="underline"
          href={`${sectionHref("passport")}?${new URLSearchParams({project:job.project,version:String(job.contextVersion.id)})}`}>{compareLabel(locale)}</a></p>}
      </div>
      <div className="scheduler-actions">
        {canEdit && <Button disabled={busy} onClick={() => edit(job)}>{c.edit}</Button>}
        {(retry || (canEdit && job.status !== "draft")) && <Button disabled={busy || job.passportChanged || !view?.executorAvailable || view.quotaState === "exhausted" || view.settings.paused} onClick={() => run(job)}>{retry ? c.retry : c.run}</Button>}
        {editable.has(job.status) && <Button disabled={busy} onClick={() => void mutate("cancel", { id: job.id })}>{c.cancel}</Button>}
        {job.status === "running" && <Button disabled={busy} onClick={() => void mutate("stop", { id: job.id })}>{c.stop}</Button>}
        {(retry || job.status === "completed" || job.status === "cancelled") && <Button disabled={busy} onClick={() => {
          if (window.confirm(c.confirmRemove)) void mutate("remove", { id: job.id });
        }}>{c.remove}</Button>}
      </div>
    </li>;
  }

  const settings = view?.settings;
  const patchSettings = (patch: Partial<Settings>) => settings && void mutate("settings", { settings: { ...settings, ...patch } });

  return <div className="scheduler-layout">
    <SchedulerSummary locale={locale} />
    {error !== undefined && <p className="scheduler-error" role="alert">{typeof error === "string" && error.startsWith("passport_") ? passportError(locale, error) : errorText(c, error)}</p>}
    <Panel className="scheduler-panel">
      <h2>{c.options}</h2>
      <p>{c.note}</p>
      {view && !view.executorAvailable && <p role="status">{c.unavailable}</p>}
      {settings && <div className="scheduler-actions">
        <label><input type="checkbox" checked={settings.enabled} disabled={busy} onChange={(e) => patchSettings({ enabled: e.target.checked })} /> {c.enable}</label>
        <label>{c.concurrency} <select value={settings.concurrency} disabled={busy} onChange={(e) => patchSettings({ concurrency: Number(e.target.value) })}>
          {[1, 2, 3].map((n) => <option key={n}>{n}</option>)}
        </select></label>
        <Button disabled={busy} onClick={() => patchSettings({ paused: !settings.paused })}>{settings.paused ? c.resume : c.pause}</Button>
      </div>}
      <h3>{c.limits}</h3>
      <p>{c.quota[view?.quotaState ?? "unknown"]}</p>
      {view?.quota && <div className="scheduler-actions">
        <span>{c.age} {Math.floor(Math.max(0, view.sampledAt - view.quota.observedAt) / 1000)} {c.seconds}</span>
        {(["primary", "secondary"] as const).map((key) => {
          const window = view.quota?.[key];
          return window && <span key={key}>{c[key]} · {window.usedPercent ?? "—"}%{window.windowMinutes ? ` · ${window.windowMinutes} ${c.minutes}` : ""}{window.resetsAt ? ` · ${c.resets} ${showDate(window.resetsAt, locale)}` : ""}</span>;
        })}
      </div>}
    </Panel>
    {editor && <Panel className="scheduler-panel">
      <h2>{editor.id ? c.edit : c.new}</h2>
      {!projects.length && <p>{c.noProjects} <a href={sectionHref("time-machine")}>AI TimeMachine</a></p>}
      <form className="scheduler-form" onSubmit={save}>
        <label>{c.name}<input ref={nameInput} value={editor.input.name} maxLength={100} required onChange={(e) => field("name", e.target.value)} /></label>
        <label>{c.project}<select required value={editor.input.project} onChange={(e) => {
          setEditor({ ...editor, suggested:undefined, input: { ...editor.input, project: e.target.value, passport: undefined } });
        }}>
          <option value="">{c.selectProject}</option>{projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
        </select></label>
        <label>{c.tool}<select value="codex" onChange={() => field("tool", "codex")}><option value="codex">Codex (App Server)</option></select></label>
        <label>{c.access}<select value={editor.input.access} onChange={(e) => {
          const access = e.target.value as Input["access"];
          setEditor({ ...editor, input: { ...editor.input, passport:undefined, access, consentWrite: false, ...(access === "workspaceWrite" ? { checkpoint: true, retries: 0 } : {}) } });
        }}>
          <option value="readOnly">{c.readOnly}</option><option value="workspaceWrite">{c.workspaceWrite}</option>
        </select></label>
        <label>{c.priority}<select value={editor.input.priority} onChange={(e) => field("priority", Number(e.target.value))}>
          {c.priorities.map((text, i) => <option value={i} key={text}>{text}</option>)}
        </select></label>
        <label>{c.order}<input type="number" value={editor.input.queueOrder} min={-10000} max={10000} required onChange={(e) => field("queueOrder", e.target.valueAsNumber || 0)} /></label>
        <label>{c.schedule}<input type="datetime-local" value={editor.date} onChange={(e) => setEditor({ ...editor, date: e.target.value, input:{...editor.input,passport:undefined} })} /></label>
        <label>{c.dependency}<select value={editor.input.dependency ?? ""} onChange={(e) => field("dependency", Number(e.target.value) || null)}>
          <option value="">{c.none}</option>{view?.jobs.filter((job) => job.id !== editor.id).map((job) => <option key={job.id} value={job.id}>{job.name}</option>)}
        </select></label>
        <label>{c.timeout}<input type="number" min={1} max={60} required value={editor.input.timeoutMinutes} onChange={(e) => field("timeoutMinutes", e.target.valueAsNumber || 0)} /></label>
        <label className="scheduler-wide">{c.description}<textarea rows={2} maxLength={800} value={editor.input.description} onChange={(e) => field("description", e.target.value)} /></label>
        <label className="scheduler-wide">{c.prompt}<textarea rows={4} maxLength={5400} value={editor.input.prompt} onChange={(e) => field("prompt", e.target.value)} /></label>
        <SchedulerContext key={`${editor.id ?? "new"}:${editor.input.project}`} project={editor.input.project} locale={locale} attached={editor.attached} enabled={editor.attach}
          suggested={editor.suggested}
          accepted={!!editor.input.passport} version={view?.jobs.find((job) => job.id === editor.id && job.project === editor.input.project)?.contextVersion?.id}
          changeEnabled={(attach) => setEditor((current) => current && ({ ...current, attach }))}
          approve={(approval) => field("passport", approval)} />
        <label className="scheduler-wide"><span><input type="checkbox" checked={editor.input.checkpoint} disabled={editor.input.access === "workspaceWrite"} onChange={(e) => field("checkpoint", e.target.checked)} /> {c.checkpoint}</span></label>
        {editor.input.access === "workspaceWrite" && <label className="scheduler-wide"><span><input required type="checkbox" checked={editor.input.consentWrite} onChange={(e) => field("consentWrite", e.target.checked)} /> {c.consentWrite}</span></label>}
        <label className="scheduler-wide"><span><input type="checkbox" checked={editor.input.automatic} onChange={(e) => field("automatic", e.target.checked)} /> {c.automaticJob}</span></label>
        <label>{c.retries}<input type="number" min={0} max={2} required disabled={editor.input.access === "workspaceWrite"} value={editor.input.retries} onChange={(e) => field("retries", e.target.valueAsNumber || 0)} /></label>
        <div className="scheduler-actions scheduler-wide">
          <Button type="submit" disabled={busy || !editor.input.prompt.trim() || (editor.attach && !editor.input.passport)}>{c.save}</Button>
          <Button type="submit" value="draft" disabled={busy || (editor.attach && !editor.input.passport)}>{c.draft}</Button>
          <Button type="button" disabled={busy} onClick={() => setEditor(undefined)}>{c.close}</Button>
        </div>
      </form>
    </Panel>}
    <Panel className="scheduler-panel">
      <div className="scheduler-actions">
        {(["queue", "calendar", "history"] as const).map((key) => <Button key={key} aria-pressed={tab === key} variant={tab === key ? "default" : "ghost"} onClick={() => setTab(key)}>{c[key]}</Button>)}
        <Button disabled={!view || busy} onClick={() => edit()}>{c.new}</Button>
      </div>
      {tab !== "history" && <div className="scheduler-actions">
        <label>{c.search} <input type="search" value={query} onChange={(e) => setQuery(e.target.value)} /></label>
        <label>{c.all} <select value={filter} onChange={(e) => setFilter(e.target.value as JobStatus | "")}>
          <option value="">{c.all}</option>{statuses.map((status) => <option key={status} value={status}>{c.statuses[status]}</option>)}
        </select></label>
        {tab === "calendar" && <label>{c.month} <input type="month" value={month} onChange={(e) => setMonth(e.target.value)} /></label>}
      </div>}
      {tab === "queue" && (filtered.length ? <ul>{filtered.map(row)}</ul> : <p>{c.noJobs}</p>)}
      {tab === "calendar" && (dates.size ? [...dates.keys()].sort().map((day) => <section key={day}>
        <h3>{new Date(`${day}T12:00`).toLocaleDateString(locale, { dateStyle: "long" })}</h3>
        <ul>{dates.get(day)?.map(row)}</ul>
      </section>) : <p>{c.noDates}</p>)}
      {tab === "history" && (view?.runs.length ? <ul>{view.runs.map((r) => <li className="scheduler-row" key={r.id}>
        <details>
          <summary>{view.jobs.find(({ id }) => id === r.job)?.name ?? `#${r.job}`} · {c.statuses[r.status]} · {showDate(r.startedAt, locale)}</summary>
          {r.endedAt && <p>{c.until} {showDate(r.endedAt, locale)}</p>}
          {r.session && <p>{c.session} {r.session}</p>}
          {r.turn && <p>{c.turn} {r.turn} · {c.events} {r.events}</p>}
          {r.model && <p>{c.model} {r.model}</p>}
          {r.totalTokens !== null && <p>{c.tokens} {r.totalTokens.toLocaleString(locale)}</p>}
          {r.tokens && <><p>{pc.counters}</p><dl className="scheduler-tallies">{(Object.keys(pc.counts) as (keyof typeof pc.counts)[]).map((key) => <div key={key}>
            <dt>{pc.counts[key]}</dt><dd>{r.tokens?.[key]?.toLocaleString(locale) ?? "—"}</dd>
          </div>)}</dl></>}
          {r.checkpoint && <p>{c.savedCheckpoint} {r.checkpoint}</p>}
          {r.error && <p>{r.error.startsWith("passport_") ? passportError(locale, r.error) : errorText(c, r.error)}</p>}
          {r.result && <><h3>{c.result}</h3><pre>{r.result}</pre>
            {resultDraft?.id===r.id ? <form className="scheduler-form" onSubmit={(event)=>{
              event.preventDefault();
              const job=view.jobs.find(({id})=>id===r.job);
              if (!job || !resultDraft.body.trim() || !resultDraft.title.trim()) return;
              void passport(job.project,"saveEntry",{entry:{...emptyEntry,title:resultDraft.title,body:resultDraft.body,
                category:"history",state:"review",source:`Scheduler #${r.id}`}}).then(() => {
                  setResultDraft(undefined); setMemoryNotice({id:r.id,text:pc.saved,failed:false});
                },(reason:unknown)=>setMemoryNotice({id:r.id,text:passportError(locale,reason),failed:true}));
            }}>
              <label className="scheduler-wide">{pc.title}<input required maxLength={50} value={resultDraft.title} onChange={(event)=>setResultDraft({...resultDraft,title:event.target.value})} /></label>
              <label className="scheduler-wide">{pc.body}<textarea required rows={6} value={resultDraft.body} maxLength={64000} onChange={(event)=>setResultDraft({...resultDraft,body:event.target.value})} /></label>
              <div className="scheduler-actions scheduler-wide">
                <Button type="submit">{smartCopy[locale].confirmNote}</Button>
                <Button type="button" variant="ghost" onClick={()=>setResultDraft(undefined)}>{pc.cancel}</Button>
              </div>
            </form> : <Button onClick={() => setResultDraft({id:r.id,title:`Codex #${r.id}`,body:r.result??""})}>{smartCopy[locale].runReview}</Button>}
            {memoryNotice?.id === r.id && <p role={memoryNotice.failed ? "alert" : "status"}>{memoryNotice.text}</p>}
          </>}
          {r.comparison && <ComparisonSummary comparison={r.comparison} locale={locale} />}
        </details>
      </li>)}</ul> : <p>{c.noRuns}</p>)}
    </Panel>
    {view && <NightAutomation view={view} locale={locale} busy={busy} save={(fields) => void mutate("night", fields)} />}
  </div>;
}
