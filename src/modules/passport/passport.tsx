import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import type { Locale } from "@/state/snapshot";
import { Builder } from "./builder";
import { CheckpointPicker, type SelectedCheckpoint } from "./checkpoints";
import { historyLabel, VersionHistory } from "./versions";
import { SmartHome } from "./smart-home";
import { smart, smartCopy } from "./smart-model";
import { cardFields, categories, emptyCard, emptyEntry, levels, passport, passportCopy, passportError, states, type Card, type DocumentReview, type Entry, type Page, type Spec, type View } from "./model";

type Project = { id: string; name: string };
const tabs = ["projects", "memory", "builder", "handoff", "transfer", "versions"] as const;
const passportLink = () => new URLSearchParams(location.hash.split("?")[1]);
const date = (time: number, locale: Locale) => new Date(time * 1000).toLocaleString(locale, { dateStyle: "medium", timeStyle: "short" });

export function PassportPage({ locale }: { locale: Locale }) {
  const c = passportCopy[locale];
  const [projects, setProjects] = useState<Project[]>([]);
  const [selected, setSelected] = useState("");
  const [error, setError] = useState<unknown>();
  const [loaded, setLoaded] = useState(false);
  const [adding, setAdding] = useState(false);
  const [newProject, setNewProject] = useState("");
  const copy = smartCopy[locale];
  useEffect(() => {
    let active = true;
    void invoke<Project[]>("time_machine", { action: { op: "projects" } }).then((rows) => {
      if (active) { setProjects(rows); setSelected(rows.find(({id}) => id===passportLink().get("project"))?.id ?? rows[0]?.id ?? ""); setLoaded(true); }
    }, (reason: unknown) => { if (active) setError(reason); });
    return () => { active = false; };
  }, []);
  return <div className="scheduler-layout">
    <Panel className="scheduler-panel">
      <div className="scheduler-actions"><label className="scheduler-actions">{c.project}<select disabled={!projects.length || adding} value={selected} onChange={(e) => setSelected(e.target.value)}>
        {!projects.length && <option value="">{c.selectProject}</option>}
        {projects.map(({ id, name }) => <option value={id} key={id}>{name}</option>)}
      </select></label><Button disabled={adding} onClick={() => {
        setAdding(true); setError(undefined);
        void invoke<Project | null>("timeline_pick_folder").then((value) => {
          if (value) {
            setProjects((current) => current.some(({id})=>id===value.id) ? current : [...current,value]);
            setNewProject(value.id); setSelected(value.id);
          }
        },setError).finally(() => setAdding(false));
      }}>{copy.folder}</Button></div>
      {loaded && !projects.length && <><p>{copy.intro}</p><p>{copy.projectMissing}</p></>}
      {error !== undefined && <p role="alert" className="scheduler-error">{passportError(locale, error)}</p>}
    </Panel>
    {selected && <ProjectPassport key={selected} project={selected} name={projects.find(({ id }) => id === selected)?.name ?? ""} locale={locale} onboarding={selected===newProject} />}
  </div>;
}

function ProjectPassport({ project, name, locale, onboarding }: { project: string; name: string; locale: Locale; onboarding:boolean }) {
  const c = passportCopy[locale];
  const [view, setView] = useState<View | null>();
  const initialVersion = Number(passportLink().get("version")) || undefined;
  const [tab, setTab] = useState<typeof tabs[number]>(() => initialVersion ? "versions" : passportLink().has("edit") ? "builder" : "projects");
  const [advanced,setAdvanced]=useState(() => !!initialVersion || passportLink().has("edit"));
  const nameOf = (key: typeof tabs[number]) => key === "versions" ? historyLabel(locale) : c[key];
  const [card, setCard] = useState<Card>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [version, setVersion] = useState(0);
  const [handoffEntry, setHandoffEntry] = useState<number>();
  const [builderSpec,setBuilderSpec] = useState<Spec>();
  const refresh = () => setVersion((value) => value + 1);
  useEffect(() => {
    let active = true;
    void passport<View | null>(project, "view").then((value) => { if (active) setView(value); },
      (reason: unknown) => { if (active) setError(passportError(locale, reason)); });
    return () => { active = false; };
  }, [project, version, locale]);
  async function mutate(op: string, fields: Record<string, unknown> = {}) {
    setBusy(true);
    setError("");
    try { setView(await passport<View | null>(project, op, fields)); setCard(undefined); }
    catch (reason) { setError(passportError(locale, reason)); }
    finally { setBusy(false); }
  }
  function openAdvanced(next:typeof tabs[number],spec?:Spec) {setBuilderSpec(spec);setAdvanced(true);setTab(next);}
  if (!advanced) return <>
    {error && <p className="scheduler-error" role="alert">{error}</p>}
    {view!==undefined && <SmartHome project={project} name={name} locale={locale} view={view} onboarding={onboarding&&!view}
      advanced={openAdvanced} updated={setView} handoff={()=><Handoff project={project} locale={locale} refresh={refresh} card={view?.card}
        build={(id)=>{setHandoffEntry(id);openAdvanced("builder");}} />} />}
  </>;
  return <>
    <Panel className="scheduler-panel">
      <h2>{view?.card.name ?? name}</h2>
      <p className="scheduler-meta">{c.localOnly}{view?.archived ? ` · ${c.archived}` : ""}</p>
      {view && <dl className="scheduler-tallies">
        <div><dt>{c.records}</dt><dd>{view.total}</dd></div>
        <div><dt>{c.awaiting}</dt><dd>{view.review}</dd></div>
        <div><dt>{c.updated}</dt><dd>{date(view.updated, locale)}</dd></div>
      </dl>}
      <nav className="scheduler-actions" aria-label="AI Passport">
        <Button type="button" variant="ghost" onClick={()=>setAdvanced(false)}>{smartCopy[locale].home}</Button>
        {tabs.map((key) => <Button key={key} aria-pressed={tab === key} variant={tab === key ? "default" : "ghost"} disabled={key !== "projects" && (!view || (view.archived && key !== "versions"))} onClick={() => { setHandoffEntry(undefined); setTab(key); }}>{nameOf(key)}</Button>)}
      </nav>
    </Panel>
    {error && <p className="scheduler-error" role="alert">{error}</p>}
    <Panel className="scheduler-panel">
      <h2>{nameOf(tab)}</h2>
      {tab === "projects" && <>
        {view === null && <p>{c.noPassport}</p>}
        {card ? <form className="scheduler-form" onSubmit={(e) => { e.preventDefault(); void mutate("save", { card }); }}>
          {cardFields.map((key) => <label key={key}>{c.card[key]}{["name", "version", "development", "stack"].includes(key)
            ? <input required={key === "name"} maxLength={key === "name" ? 53 : 1000} value={card[key]} onChange={(e) => setCard({ ...card, [key]: e.target.value })} />
            : <textarea rows={2} maxLength={2400} value={card[key]} onChange={(e) => setCard({ ...card, [key]: e.target.value })} />}</label>)}
          <div className="scheduler-actions scheduler-wide">
            <Button type="submit" disabled={busy}>{c.save}</Button>
            <Button type="button" disabled={busy} onClick={() => setCard(undefined)}>{c.cancel}</Button>
          </div>
        </form> : <>
          {view && <dl className="passport-details">
            {cardFields.filter((key) => key !== "name" && view.card[key]).map((key) => <div key={key}><dt>{c.card[key]}</dt><dd>{view.card[key]}</dd></div>)}
          </dl>}
          {view !== undefined && <div className="scheduler-actions">
            {!view?.archived && <Button disabled={busy} onClick={() => setCard(view?.card ?? { ...emptyCard, name: name.slice(0, 53) })}>{view ? c.edit : c.create}</Button>}
            {view && <>
              <Button disabled={busy} onClick={() => void mutate("archive", { archived: !view.archived })}>{view.archived ? c.restore : c.archive}</Button>
              <Button disabled={busy} onClick={() => { if (window.confirm(c.removeCard)) void mutate("delete", { confirm: true }); }}>{c.delete}</Button>
            </>}
          </div>}
        </>}
      </>}
      {tab === "projects" && view && !view.archived && !card && <CheckpointPicker project={project} locale={locale} />}
      {tab === "versions" && view && <VersionHistory project={project} locale={locale} initial={initialVersion} />}
      {view && !view.archived && tab === "memory" && <Memory project={project} locale={locale} refresh={refresh} />}
      {view && !view.archived && tab === "builder" && <Builder project={project} view={view} locale={locale} refresh={refresh} entry={handoffEntry} initial={builderSpec} />}
      {view && !view.archived && tab === "handoff" && <Handoff project={project} locale={locale} card={view.card} refresh={refresh} build={(id) => { setHandoffEntry(id); setTab("builder"); }} />}
      {view && !view.archived && tab === "transfer" && <>
        <Import project={project} locale={locale} refresh={refresh} />
        <p>{c.draftHelp}</p>
        <Button className="justify-self-start" onClick={() => setTab("builder")}>{c.builder}</Button>
      </>}
    </Panel>
  </>;
}

function Memory({ project, locale, refresh }: { project: string; locale: Locale; refresh: () => void }) {
  const c = passportCopy[locale];
  const [list, setList] = useState<Page>();
  const [filter, setFilter] = useState({ query: "", category: "", state: "", page: 0 });
  const [edit, setEdit] = useState<Entry>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [version, setVersion] = useState(0);
  useEffect(() => {
    let active = true;
    const timer = window.setTimeout(() => {
      void passport<Page>(project, "searchTitles", filter).then((value) => { if (active) setList(value); },
        (reason: unknown) => { if (active) setError(passportError(locale, reason)); });
    }, 140);
    return () => { active = false; window.clearTimeout(timer); };
  }, [filter, project, version, locale]);
  async function write(op: string, fields: Record<string, unknown>) {
    setBusy(true);
    setError("");
    try {
      await passport(project, op, fields);
      setEdit(undefined); setVersion((value) => value + 1); refresh();
    } catch (reason) { setError(passportError(locale, reason)); }
    finally { setBusy(false); }
  }
  return <div className="scheduler-layout">
    <div className="scheduler-actions">
      <label>{c.search} <input type="search" value={filter.query} maxLength={256} onChange={(e) => setFilter({ ...filter, query: e.target.value, page: 0 })} /></label>
      <label>{c.category} <select value={filter.category} onChange={(e) => setFilter({ ...filter, category: e.target.value, page: 0 })}>
        <option value="">{c.all}</option>{categories.map((key) => <option key={key} value={key}>{c.categories[key]}</option>)}
      </select></label>
      <label>{c.state} <select value={filter.state} onChange={(e) => setFilter({ ...filter, state: e.target.value, page: 0 })}>
        <option value="">{c.all}</option>{states.map((key) => <option key={key} value={key}>{c.states[key]}</option>)}
      </select></label>
      <Button disabled={busy} onClick={() => setEdit({ ...emptyEntry })}>{c.newEntry}</Button>
    </div>
    {edit && <form className="scheduler-form" onSubmit={(e) => { e.preventDefault(); void write("saveEntry", { entry: edit }); }}>
      <label className="scheduler-wide">{c.title}<input autoFocus required value={edit.title} maxLength={66} onChange={(e) => setEdit({ ...edit, title: e.target.value })} /></label>
      <label className="scheduler-wide">{c.body}<textarea required rows={7} maxLength={64000} value={edit.body} onChange={(e) => setEdit({ ...edit, body: e.target.value })} /></label>
      <label>{c.category}<select value={edit.category} onChange={(e) => setEdit({ ...edit, category: e.target.value as Entry["category"] })}>
        {categories.map((key) => <option value={key} key={key}>{c.categories[key]}</option>)}
      </select></label>
      <label>{c.tags}<input value={edit.tags} maxLength={165} onChange={(e) => setEdit({ ...edit, tags: e.target.value })} /></label>
      <label>{c.source}<input value={edit.source} maxLength={680} onChange={(e) => setEdit({ ...edit, source: e.target.value })} /></label>
      <label>{c.state}<select value={edit.state} onChange={(e) => setEdit({ ...edit, state: e.target.value as Entry["state"] })}>
        {states.map((key) => <option value={key} key={key}>{c.states[key]}</option>)}
      </select></label>
      <label>{c.sensitivity}<select value={edit.sensitivity} onChange={(e) => setEdit({ ...edit, sensitivity: e.target.value as Entry["sensitivity"], share: false })}>
        {levels.map((key) => <option value={key} key={key}>{c.levels[key]}</option>)}
      </select></label>
      <div className="scheduler-wide passport-options">
        <label><span><input type="checkbox" checked={edit.pinned} onChange={(e) => setEdit({ ...edit, pinned: e.target.checked })} /> {c.pinned}</span></label>
        <label><span><input type="checkbox" checked={edit.share} disabled={edit.sensitivity !== "shareable" || edit.state !== "current"} onChange={(e) => setEdit({ ...edit, share: e.target.checked })} /> {c.share}</span></label>
      </div>
      <div className="scheduler-actions scheduler-wide"><Button type="submit" disabled={busy}>{c.save}</Button><Button type="button" disabled={busy} onClick={() => setEdit(undefined)}>{c.cancel}</Button></div>
    </form>}
    {error && <p role="alert" className="scheduler-error">{error}</p>}
    {list && !list.records.length && <p>{c.empty}</p>}
    <ul>{list?.records.map((record) => <li className="scheduler-row" key={record.id}>
      <EntryDetails record={record} project={project} locale={locale} />
      <div className="scheduler-meta">{c.categories[record.category]} · {c.states[record.state]} · {record.share && record.sensitivity==="shareable" && record.state==="current" ? c.levels.shareable : smartCopy[locale].remainsPrivate}{record.pinned ? ` · ${c.pinned}` : ""}{record.updated && ` · ${date(record.updated, locale)}`}</div>
      <div className="scheduler-actions">
        <Button variant="ghost" disabled={busy} onClick={() => void passport<Entry>(project,"entry",{id:record.id}).then(setEdit,(reason:unknown) => setError(passportError(locale,reason)))}>{c.edit}</Button>
        <Button variant="ghost" disabled={busy} onClick={() => void passport<Entry>(project,"entry",{id:record.id}).then(
          (entry) => write("saveEntry",{entry:{...entry,state:entry.state==="archived" ? "review" : "archived",share:false}}),(reason:unknown) => setError(passportError(locale,reason)))}>{record.state === "archived" ? c.restore : c.archive}</Button>
        <Button variant="ghost" disabled={busy} onClick={() => { if (window.confirm(c.removeEntry)) void write("deleteEntry", { id: record.id, confirm: true }); }}>{c.delete}</Button>
      </div>
    </li>)}</ul>
    <div className="scheduler-actions">
      <Button disabled={filter.page === 0} onClick={() => setFilter({ ...filter, page: filter.page - 1 })}>{c.prev}</Button>
      <Button disabled={!list?.more} onClick={() => setFilter({ ...filter, page: filter.page + 1 })}>{c.next}</Button>
    </div>
  </div>;
}

function EntryDetails({record,project,locale}:{record:Entry;project:string;locale:Locale}) {
  const [expanded,setExpanded] = useState(false);
  const [content,setContent] = useState("");
  useEffect(() => {
    if (!expanded) return;
    let active = true;
    void passport<Entry>(project,"entry",{id:record.id}).then((value) => { if (active) setContent(value.body); },
      (reason:unknown) => { if (active) setContent(passportError(locale,reason)); });
    return () => { active=false; };
  },[expanded,locale,project,record.id,record.updated]);
  return <details onToggle={(e) => { const opened=e.currentTarget.open; setExpanded(opened); if (!opened) setContent(""); }}>
    <summary>{record.title}</summary>
    {expanded && <>
      <pre className="passport-preview" tabIndex={0}>{content}</pre>
      {record.source && <p>{passportCopy[locale].source}: {record.source}</p>}
      {record.tags && <p>{passportCopy[locale].tags}: {record.tags}</p>}
      {record.category === "handoff" && record.id !== null && <CheckpointPicker project={project} locale={locale} entry={record.id} />}
    </>}
  </details>;
}

function Handoff({ project, locale, refresh, build, card }: { project: string; locale: Locale; refresh: () => void; build: (id: number) => void; card?: Card }) {
  const c = passportCopy[locale];
  const copy = smartCopy[locale];
  const [title, setTitle] = useState(() => card?.name.slice(0,49) ?? "");
  const [fields, setFields] = useState<string[]>(() => ["","",[card?.name,card?.version,card?.description,card?.development].filter(Boolean).join(" · ")]);
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState("");
  const [error, setError] = useState(false);
  const [share, setShare] = useState(false);
  const [checkpoints, setCheckpoints] = useState<SelectedCheckpoint[]>([]);
  const [picker, setPicker] = useState(0);
  const [sources,setSources]=useState<Partial<Record<number,string>>>(() => card ? {2:copy.home} : {});
  const [memory,setMemory]=useState<Entry[]>();
  const [query,setQuery]=useState("");
  function fillText(index:number, text:string, source:string) {
    setFields((previous)=>Object.assign([...previous],{[index]:text}));
    setSources((previous)=>({...previous,[index]:source}));
  }
  async function load(work:()=>Promise<void>) {
    setBusy(true);setError(false);setFeedback("");
    try {await work();}catch(reason){setError(true);setFeedback(passportError(locale,reason));}finally{setBusy(false);}
  }
  return <form className="scheduler-form" onSubmit={(e) => {
    e.preventDefault();
    setBusy(true); setFeedback(""); setError(false);
    const parts = c.handoffFields.slice(0,-1).map((label, index) => fields[index]?.trim() ? `## ${label}\n\n${fields[index]}` : "").filter(Boolean);
    if (checkpoints.length) parts.push(`## ${c.handoffFields.at(-1)}\n\n${checkpoints.map(({id,name}) => `- ${name} (${id})`).join("\n")}`);
    const body = parts.join("\n\n");
    void passport<{id:number}>(project, "saveHandoff", { checkpoints:checkpoints.map(({id})=>id),entry: { ...emptyEntry, title, body, category: "handoff", sensitivity:share ? "shareable" : "private", share } }).then(({ id }) => {
      setTitle(""); setFields([]); setSources({}); setCheckpoints([]); setPicker((value)=>value+1); setFeedback(c.handoffSaved); refresh();
      if (share) build(id);
    }, (reason: unknown) => { setError(true); setFeedback(passportError(locale, reason)); }).finally(() => setBusy(false));
  }}>
    <div className="scheduler-actions scheduler-wide">
      <Button type="button" variant="ghost" disabled={busy} onClick={()=>void load(async()=>{
        const run=await smart<{id:number;name:string;result:string}|null>(project,"lastRun");
        if (run) fillText(1,run.result,`Scheduler #${run.id} · ${run.name}`); else setFeedback(copy.noRun);
      })}>{copy.runSource}</Button>
      <Button type="button" variant="ghost" disabled={busy} onClick={()=>void load(async()=>{
        const page=await passport<Page>(project,"searchTitles",{query,category:"",state:"current",page:0});
        setMemory(page.records);
      })}>{copy.memorySource}</Button>
      <label>{c.search}<input value={query} onChange={(event)=>setQuery(event.target.value)} /></label>
      {memory && <label>{copy.memorySource}<select value="" disabled={busy} onChange={(event)=>{
        const id=Number(event.target.value);
        if (id) void load(async()=>{
          const note=await passport<Entry>(project,"entry",{id});
          fillText(note.category==="issues"?4:2,note.body,note.title);
        });
      }}><option value="">{memory.length ? "—" : c.empty}</option>{memory.map((note) => <option key={note.id} value={note.id??""}>{note.title}</option>)}</select></label>}
    </div>
    <label className="scheduler-wide">{c.title}<input required maxLength={66} value={title} onChange={(e) => setTitle(e.target.value)} /></label>
    {c.handoffFields.slice(0,-1).map((label, index) => <label key={label}>{label}<textarea rows={2} maxLength={2048} value={fields[index] ?? ""} onChange={(e) => {
      const value = e.target.value;
      setFields((previous) => Object.assign([...previous], { [index]: value }));
    }} />{sources[index] && <small className="scheduler-meta">{copy.source} · {sources[index]}</small>}</label>)}
    <CheckpointPicker key={picker} project={project} locale={locale} onChange={setCheckpoints} />
    <label className="scheduler-wide"><span><input type="checkbox" checked={share} onChange={(e) => setShare(e.target.checked)} /> {c.share}</span></label>
    <Button className="justify-self-start" type="submit" disabled={busy || (!checkpoints.length && !fields.some((value) => value?.trim()))}>{c.save}</Button>
    {feedback && <p className={error ? "scheduler-error scheduler-wide" : "scheduler-wide"} role={error ? "alert" : "status"}>{feedback}</p>}
  </form>;
}

function Import({ project, locale, refresh }: { project: string; locale: Locale; refresh: () => void }) {
  const c = passportCopy[locale];
  const [document, setDocument] = useState<DocumentReview>();
  const [mode, setMode] = useState("separate");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  async function perform(work: () => Promise<void>) {
    setError(""); setNotice(""); setBusy(true);
    try { await work(); }
    catch (reason) { setError(passportError(locale, reason)); }
    finally { setBusy(false); }
  }
  return <div className="scheduler-layout">
    <Button className="justify-self-start" disabled={busy} onClick={() => void perform(async () => {
      const preview = await invoke<DocumentReview | null>("passport_pick", { project });
      setDocument(preview ?? undefined);
      setMode(preview?.duplicates ? "skip" : "separate");
    })}>{c.importFile}</Button>
    <p>{c.importReview}</p>
    {document && <>
      <p>{c.source}: {document.source} · {c.duplicate}: {document.duplicates}</p>
      <pre className="passport-preview" tabIndex={0} aria-label={c.preview}>{document.body}</pre>
      {document.duplicates > 0 && <label>{c.duplicate} <select disabled={busy} value={mode} onChange={(e) => setMode(e.target.value)}>
        <option value="skip">{c.skip}</option><option value="update">{c.update}</option><option value="separate">{c.separate}</option>
      </select></label>}
      <Button className="justify-self-start" disabled={busy} onClick={() => void perform(async () => {
        await invoke("passport_import", { project, hash: document.hash, mode });
        setDocument(undefined); refresh(); if (mode !== "skip") setNotice(c.saved);
      })}>{mode === "skip" ? c.skip : c.importConfirm}</Button>
    </>}
    {error && <p role="alert" className="scheduler-error">{error}</p>}
    {notice && <p role="status">{notice}</p>}
  </div>;
}
