import { invoke } from "@tauri-apps/api/core";
import { ArrowRight, BookOpen, CalendarClock, FileSearch, FolderPlus, PanelsTopLeft, Share2, Sparkles } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import { formatBytes } from "@/lib/bytes";
import type { Locale } from "@/state/snapshot";
import { ContextPreview } from "./builder";
import { emptyCard, passport, passportCopy, passportError, type Card, type Spec, type View } from "./model";
import { prepareScheduler, smart, smartCopy, type Recommendation, type Scan, type Source } from "./smart-model";

type Mode = "home" | "wizard" | "update" | "session" | "schedule" | "handoff";
type Pick = { token: string; share: boolean };
type Picks = Record<string, Pick>;
const fields = ["name", "version", "description", "stack", "build", "test", "docs"] as const;
const selectable = (source: Source) => source.token && (source.status === "new" || source.status === "changed");
const errorText = (locale: Locale, error: unknown) =>
  error === "passport_changed" ? (locale === "ru" ? "Файл или запись изменились. Проверьте проект ещё раз." : "A file or record changed. Scan the project again.") : passportError(locale, error);

export function SmartHome({ project, name, locale, view, advanced, updated, handoff, onboarding }: {
  project: string; name: string; locale: Locale; view: View | null | undefined; onboarding: boolean;
  advanced: (tab: "projects" | "builder" | "memory", spec?:Spec) => void; updated: (view: View) => void; handoff: () => ReactNode;
}) {
  const c = smartCopy[locale];
  const [mode, setMode] = useState<Mode>(onboarding ? "wizard" : "home");
  if (mode === "wizard" || mode === "update") return <DocumentWorkflow
    key={mode} project={project} name={name} locale={locale} creating={mode === "wizard"}
    close={() => setMode("home")} updated={updated} prepare={() => setMode("session")} />;
  if (mode === "session" || mode === "schedule") return <Session
    key={mode} project={project} locale={locale} schedule={mode === "schedule"} close={() => setMode("home")} advanced={advanced} />;
  if (mode === "handoff") return <Panel className="scheduler-panel smart-workflow">
    <Button className="justify-self-start" variant="ghost" onClick={() => setMode("home")}>{c.cancel}</Button>
    <h2>{c.handoff}</h2><p>{c.handoffHint}</p>{handoff()}
  </Panel>;
  const actions = [
    { Icon: FolderPlus, label: c.create, hint: c.createHint, run: () => setMode("wizard"), show: view === null, available: true },
    { Icon: FileSearch, label: c.update, hint: c.updateHint, run: () => setMode("update"), show: !!view, available: !!view && !view.archived },
    { Icon: Sparkles, label: c.session, hint: c.sessionHint, run: () => setMode("session"), show: true, available: !!view && !view.archived },
    { Icon: CalendarClock, label: c.schedule, hint: c.scheduleHint, run: () => setMode("schedule"), show: true, available: !!view && !view.archived },
    { Icon: Share2, label: c.handoff, hint: c.handoffHint, run: () => setMode("handoff"), show: true, available: !!view && !view.archived },
    { Icon: PanelsTopLeft, label: c.advanced, hint: c.advancedHint, run: () => advanced("projects"), show: true, available: true },
  ];
  return <div className="smart-home">
    <Panel className="scheduler-panel smart-overview">
      <div>
        <h2>{view?.card.name || name}{view?.card.version && <span className="smart-version">{view.card.version}</span>}</h2>
        <p>{view?.card.description || (view === null ? c.empty : c.intro)}</p>
        {view?.card.stack && <p className="scheduler-meta">{view.card.stack}</p>}
      </div>
      {view && <dl className="passport-details smart-stats">
        <div><dt>{c.memoryState}</dt><dd>{view.archived ? c.archived : view.total ? c.ready : c.noNotes}</dd></div>
        <div><dt>{passportCopy[locale].records}</dt><dd>{view.total}</dd></div>
        <div><dt>{c.documents}</dt><dd>{view.documents}</dd></div>
        <div><dt>{c.changes}</dt><dd>{view.pending}</dd></div>
        <div><dt>{passportCopy[locale].updated}</dt><dd>{new Date(view.updated * 1000).toLocaleString(locale)}</dd></div>
      </dl>}
    </Panel>
    <div className="smart-actions">
      {actions.filter(({ show }) => show).map(({ Icon, label, hint, run, available }) =>
        <button type="button" className="panel smart-action" key={label} onClick={run} disabled={!available}>
          <Icon aria-hidden="true" size={19} /><span><strong>{label}</strong><span>{hint}</span></span><ArrowRight aria-hidden="true" size={15} />
        </button>)}
    </div>
    {view && <p className="scheduler-meta">{c.privateOnly}</p>}
  </div>;
}

function DocumentWorkflow({ project, name, locale, creating, close, updated, prepare }: {
  project: string; name: string; locale: Locale; creating: boolean;
  close: () => void; updated: (view: View) => void; prepare: () => void;
}) {
  const c = smartCopy[locale];
  const base = passportCopy[locale];
  const [step, setStep] = useState(0);
  const [scan, setScan] = useState<Scan>();
  const [selected, setSelected] = useState<Picks>({});
  const [card, setCard] = useState<Card>(() => ({ ...emptyCard, name }));
  const [busy, setBusy] = useState(!creating);
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");
  const firstScan=useRef<Promise<[Scan,View]> | undefined>(undefined);
  useEffect(()=>{
    if (creating) return;
    let active=true;
    firstScan.current ??= smart<Scan>(project,"scan").then(async (scan)=>[scan,await passport<View>(project,"view")]);
    void firstScan.current.then(([value,view])=>{
      if (active) {setScan(value);updated(view);}
    },(reason:unknown)=>{if(active)setError(errorText(locale,reason));}).finally(()=>{if(active)setBusy(false);});
    return ()=>{active=false;};
  },[creating,locale,project,updated]);
  async function perform(task: () => Promise<void>) {
    setBusy(true); setError(""); setNotice("");
    try { await task(); } catch (reason) { setError(errorText(locale,reason)); } finally { setBusy(false); }
  }
  function discover() {
    void perform(async () => {
      const found = await smart<Scan>(project,"scan");
      setSelected({}); setScan(found);
      if (creating) {
        setCard({ ...emptyCard, name, ...Object.fromEntries(Object.entries(found.fields).map(([field, value]) => [field,value.value])) });
        setStep(1);
      } else updated(await passport<View>(project,"view"));
    });
  }
  function apply() {
    void perform(async () => {
      const selection = Object.entries(selected).map(([path,value]) => ({path,...value}));
      const result = await smart<View>(project,"apply",{card:creating ? card : null,selection});
      updated(result); setSelected({});
      if (creating) setStep(4);
      else { setScan(await smart<Scan>(project,"scan")); setNotice(c.updated); }
    });
  }
  const documents = scan?.documents.filter(({status}) => creating || status !== "current") ?? [];
  return <Panel className="scheduler-panel smart-workflow">
    <div className="scheduler-actions">
      <Button type="button" disabled={busy} variant="ghost" onClick={close}>{c.cancel}</Button>
      {!creating && scan && <Button type="button" disabled={busy} variant="ghost" onClick={discover}>{c.search}</Button>}
    </div>
    <h2>{creating ? c.create : c.update}</h2>
    {creating && <ol className="smart-steps" aria-label={c.create}>{c.steps.map((label,index) =>
      <li key={label} aria-current={index===step ? "step" : undefined}>{index+1}. {label}</li>)}</ol>}
    {((creating && step === 0) || (!creating && !scan)) && <>
      <p><strong>{name}</strong></p><p>{creating ? c.createHint : c.updateHint}</p>
      <Button className="justify-self-start" disabled={busy} onClick={discover}>{c.search}</Button>
    </>}
    {((creating && step === 1) || (!creating && scan)) && <>
      <p>{creating ? c.guide : c.keepHint}</p>
      {documents.length ? <Documents key={scan?.documents.map(({path,token,status})=>path+(token??status)).join()} project={project} locale={locale}
        sources={documents} selected={selected} onChange={setSelected} refresh={discover} busy={busy} /> : <p>{creating ? c.noFiles : c.noChanges}</p>}
      {creating ? <Button className="justify-self-start" disabled={busy} onClick={() => setStep(2)}>{c.next}</Button>
        : <Button className="justify-self-start" disabled={busy || !Object.keys(selected).length} onClick={apply}>{c.apply}</Button>}
    </>}
    {creating && step === 2 && <>
      <p>{c.localSuggestion}</p>
      <form className="scheduler-form" onSubmit={(event) => { event.preventDefault(); setStep(3); }}>
        {fields.map((field) => <label key={field}>{base.card[field]}
          {field === "description" ? <textarea value={card[field]} maxLength={1000} rows={3} onChange={(event) => setCard({...card,[field]:event.target.value})} />
            : <input value={card[field]} required={field==="name"} maxLength={field==="name" ? 160 : 1000} onChange={(event) => setCard({...card,[field]:event.target.value})} />}
          {(scan?.fields[field] || field==="name") && <small className="scheduler-meta">{c.source} · {scan?.fields[field]?.source ?? c.fromFolder}</small>}
        </label>)}
        <div className="scheduler-actions scheduler-wide">
          <Button type="button" variant="ghost" onClick={() => setStep(1)}>{c.back}</Button>
          <Button type="submit">{c.next}</Button>
        </div>
      </form>
    </>}
    {creating && step === 3 && <>
      <p>{c.confirmation}</p>
      <p><strong>{card.name}</strong>{card.version && ` · ${card.version}`}{card.stack && ` · ${card.stack}`}</p>
      <Documents project={project} locale={locale} sources={documents.filter(({path}) => selected[path])}
        selected={selected} onChange={setSelected} busy={busy} confirm />
      <div className="scheduler-actions">
        <Button type="button" disabled={busy} variant="ghost" onClick={() => setStep(2)}>{c.back}</Button>
        <Button type="button" disabled={busy} onClick={apply}>{c.finish}</Button>
      </div>
    </>}
    {creating && step === 4 && <>
      <p role="status">{c.done}</p><p>{c.sessionHint}</p>
      <Button className="justify-self-start" onClick={prepare}>{c.session}</Button>
    </>}
    {error && <p role="alert" className="scheduler-error">{error}</p>}
    {notice && <p role="status">{notice}</p>}
  </Panel>;
}

function Documents({ project, locale, sources, selected, onChange, busy, confirm, refresh }: {
  project: string; locale: Locale; sources: Source[]; selected: Picks;
  onChange: (selection: Picks) => void; busy: boolean; confirm?: boolean; refresh?: () => void;
}) {
  const c = smartCopy[locale];
  const [page, setPage] = useState(0);
  const pageSize = 8;
  const visible = sources.slice(page*pageSize,(page+1)*pageSize);
  return <div className="scheduler-layout">
    <div className="scheduler-actions">
      <p>{c.discovered} {sources.length} · {c.selection} {Object.keys(selected).length}</p>
      {!confirm && sources.some(selectable) && <Button type="button" variant="ghost" disabled={busy} onClick={() => {
        const next = {...selected};
        for (const file of sources.filter(selectable).slice(0,32)) {
          if (file.token && Object.keys(next).length < 32) next[file.path] ??= {token:file.token,share:false};
        }
        onChange(next);
      }}>{c.selectAll}</Button>}
    </div>
    <ul className="smart-documents">{visible.map((file) => <SourceRow key={file.path} project={project} locale={locale} file={file}
      picked={selected[file.path]} busy={busy} refresh={refresh} canPick={Object.keys(selected).length<32 || !!selected[file.path]}
      set={(pick) => {
        const next = {...selected};
        if (pick) next[file.path]=pick; else delete next[file.path];
        onChange(next);
      }} />)}</ul>
    {sources.length>pageSize && <div className="scheduler-actions">
      <Button type="button" disabled={page===0} onClick={() => setPage(page-1)}>{c.back}</Button>
      <span>{page+1} / {Math.ceil(sources.length/pageSize)}</span>
      <Button type="button" disabled={(page+1)*pageSize>=sources.length} onClick={() => setPage(page+1)}>{c.next}</Button>
    </div>}
  </div>;
}

function SourceRow({ project, locale, file, picked, set, busy, canPick, refresh }: {
  project: string; locale: Locale; file: Source; picked?: Pick; set: (pick?: Pick) => void; busy: boolean; canPick: boolean; refresh?: () => void;
}) {
  const c = smartCopy[locale];
  const [detail, setDetail] = useState<Source>();
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  function reveal() {
    setLoading(true); setError("");
    void smart<Source>(project,"document",{path:file.path}).then((value) => {
      if (value.token!==file.token && file.token) { set(undefined); setError(errorText(locale,"passport_changed")); return; }
      setDetail(value);
    },(reason:unknown) => setError(errorText(locale,reason))).finally(() => setLoading(false));
  }
  return <li className="smart-document passport-change">
    <div className="smart-document-heading">
      {selectable(file) ? <label><input disabled={busy || !canPick} type="checkbox" checked={!!picked}
        onChange={(event) => set(event.target.checked && file.token ? {token:file.token,share:false}:undefined)} /> <strong>{file.path}</strong></label> : <strong>{file.path}</strong>}
      <span className="scheduler-meta">{c.status[file.status]} · {passportCopy[locale].categories[file.category]}{file.bytes!==null && ` · ${formatBytes(file.bytes,locale)}`}</span>
    </div>
    {file.token && <Button type="button" variant="ghost" className="justify-self-start" disabled={busy || loading}
      aria-expanded={!!detail} onClick={() => detail ? setDetail(undefined) : reveal()}>{detail ? passportCopy[locale].close : c.open}</Button>}
    {file.status==="missing" && refresh && <Button type="button" variant="ghost" disabled={busy || loading} onClick={() => {
      setLoading(true);
      void smart(project,"keepMissing",{path:file.path}).then(refresh,(reason:unknown) => setError(errorText(locale,reason))).finally(() => setLoading(false));
    }}>{c.keep}</Button>}
    {detail && <div className="passport-details">
      {detail.before && <section><h3>{c.previous}</h3><pre className="passport-preview" tabIndex={0}>{detail.before}</pre></section>}
      <section><h3>{c.current}</h3><pre className="passport-preview" tabIndex={0}>{detail.body}</pre></section>
    </div>}
    {detail && picked && <label><input type="checkbox" disabled={busy} checked={picked.share} onChange={(event) => set({...picked,share:event.target.checked})} /> {c.shareDoc}</label>}
    {picked && !picked.share && <small className="scheduler-meta">{c.remainsPrivate}</small>}
    {file.imported && <small className="scheduler-meta">{c.imported} · {new Date(file.imported*1000).toLocaleString(locale)}</small>}
    {file.checked && <small className="scheduler-meta">{c.checked} · {new Date(file.checked*1000).toLocaleString(locale)}</small>}
    {error && <p role="alert" className="scheduler-error">{error}</p>}
  </li>;
}

function Session({ project, locale, schedule, close, advanced }: {
  project: string; locale: Locale; schedule: boolean; close: () => void; advanced: (key: "builder" | "memory", spec?:Spec) => void;
}) {
  const c = smartCopy[locale];
  const base = passportCopy[locale];
  const [target, setTarget] = useState("codex");
  const [kind, setKind] = useState<keyof typeof c.kinds>("continue");
  const [goal, setGoal] = useState("");
  const [result, setResult] = useState<Recommendation>();
  const [approved, setApproved] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const purpose = goal.trim() || c.kinds[kind];
  function reset() { setResult(undefined); setApproved(false); setNotice(""); setError(""); }
  async function perform(task: () => Promise<void>) {
    setBusy(true); setError(""); setNotice("");
    try { await task(); } catch (reason) { setError(errorText(locale,reason)); } finally { setBusy(false); }
  }
  function send(copy: boolean) {
    if (!result || !approved) return;
    void perform(async () => {
      const saved = await invoke<string | null>("passport_export",{project,copy,approval:{spec:result.spec,hash:result.preview.hash,confirm:true}});
      if (copy || saved) setNotice(copy ? c.copied : c.saved);
    });
  }
  return <Panel className="scheduler-panel smart-workflow">
    <Button className="justify-self-start" variant="ghost" onClick={close}>{c.cancel}</Button>
    <h2>{schedule ? c.schedule : c.session}</h2>
    <p>{schedule ? c.draftHint : c.sessionHint}</p>
    <form className="scheduler-form" onSubmit={(event) => {
      event.preventDefault(); reset(); void perform(async () => setResult(await smart<Recommendation>(project,"recommend",{kind,goal:purpose,target})));
    }}>
      {!schedule && <label>{c.target}<select value={target} disabled={busy} onChange={(event) => {setTarget(event.target.value);reset();}}>
        <option value="codex">Codex</option><option value="claude">Claude Code</option><option value="other">{locale==="ru" ? "Другой ИИ-инструмент" : "Other AI tool"}</option>
      </select></label>}
      <label>{c.goal}<select value={kind} disabled={busy} onChange={(event) => {setKind(event.target.value as keyof typeof c.kinds);reset();}}>
        {Object.keys(c.kinds).map((value) => <option key={value} value={value}>{c.kinds[value as keyof typeof c.kinds]}</option>)}
      </select></label>
      <label className="scheduler-wide">{c.purpose}<input disabled={busy} maxLength={160} value={goal} onChange={(event) => {setGoal(event.target.value);reset();}} /></label>
      <Button type="submit" className="justify-self-start" disabled={busy}>{c.suggest}</Button>
    </form>
    {result && <>
      <div className="smart-context-summary">
        <section><h3>{c.selected} · {result.selected.length}</h3>
          {result.selected.length ? <ul>{result.selected.map((record) => <li key={record.id}>{record.title} <small className="scheduler-meta">{c.reason[record.reason]}</small></li>)}</ul> : <p>{c.noSelected}</p>}
        </section>
        <section><h3>{c.excluded}</h3><p>{c.privateCount} · {result.private}</p><p>{c.otherCount} · {result.excluded}</p>
          <Button type="button" variant="ghost" onClick={() => advanced("memory")}><BookOpen size={15} aria-hidden="true" /> {base.memory}</Button>
        </section>
      </div>
      <ContextPreview preview={result.preview} locale={locale} />
      {!result.preview.blocked && (schedule
        ? <Button className="justify-self-start" onClick={() => {
          prepareScheduler({project,goal:purpose,spec:result.spec}); location.hash="#/scheduler?passportDraft=1";
        }}>{c.draft}</Button>
        : <>
          <label><input type="checkbox" disabled={busy} checked={approved} onChange={(event) => setApproved(event.target.checked)} /> {base.approve}</label>
          <div className="scheduler-actions">
            <Button disabled={busy || !approved} onClick={() => send(true)}>{c.copy}</Button>
            <Button disabled={busy || !approved} onClick={() => send(false)}>{c.saveFile}</Button>
            <Button type="button" variant="ghost" onClick={() => advanced("builder", result.spec)}>{base.builder}</Button>
          </div>
        </>)}
    </>}
    {error && <p role="alert" className="scheduler-error">{error}</p>}
    {notice && <p role="status">{notice}</p>}
  </Panel>;
}
