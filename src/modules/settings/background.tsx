import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Bell } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import { noticeLabels, type NoticeKind } from "@/lib/notice-labels";
import type { Locale } from "@/state/snapshot";

type Prefs = {
  trayOnClose: boolean; startHidden: boolean; resumeBackground: boolean;
  taskComplete: boolean; errors: boolean; quotas: boolean; checkpoints: boolean;
  devices: boolean; doNotDisturb: boolean; quiet: boolean; quietFrom: number; quietUntil: number;
};
const routes = {
  scheduler: "scheduler", tasks: "task-manager", timeline: "time-machine",
  connect: "connect", security: "connect", system: "settings",
} as const;
type Notice = {
  id: number; kind: NoticeKind; category: keyof typeof routes; severity: "info" | "warning" | "error";
  at: number; read: boolean; job: number | null;
};
type View = { preferences: Prefs; autostart: boolean; unread: number; items: Notice[] };
type Action = { op: "view" | "readAll" | "clear" } | { op: "read"; id: number; read: boolean }
  | { op: "remove"; id: number } | { op: "preferences"; preferences: Prefs; autostart: boolean };
const event = "acc://notices/changed";

const copy = {
  en: {
    center: "Notifications", unread: "unread", all: "All", allRead: "Mark all read", clear: "Clear history", confirm: "Clear notification history?",
    close: "Close", read: "Mark read", unreadAction: "Mark unread", open: "Open", remove: "Delete", empty: "No notifications match.",
    category: "Category", severity: "Severity", error: "Could not read or save background settings and notifications.",
    heading: "Background operation", autostart: "Open AI Control Center at Windows sign-in", from: "From", to: "Until",
    security: "Security", system: "System", info: "Information", warning: "Attention", errorLevel: "Error",
    trayOnClose: "Hide in the system tray when closing the window", startHidden: "Start in the tray at sign-in",
    resumeBackground: "Continue authorized automation at sign-in", taskComplete: "System notifications for task completion",
    errors: "System notifications for errors and approvals", quotas: "System notifications for quotas",
    checkpoints: "System notifications for checkpoints", devices: "System notifications for connected or revoked devices",
    doNotDisturb: "Do not disturb", quiet: "Quiet hours", apply: "Apply quiet hours",
  },
  ru: {
    center: "Уведомления", unread: "непрочитанных", all: "Все", allRead: "Отметить все прочитанными", clear: "Очистить историю", confirm: "Очистить историю уведомлений?",
    close: "Закрыть", read: "Прочитано", unreadAction: "Сделать непрочитанным", open: "Открыть", remove: "Удалить", empty: "Подходящих уведомлений нет.",
    category: "Категория", severity: "Важность", error: "Не удалось прочитать или сохранить фоновые настройки и уведомления.",
    heading: "Фоновая работа", autostart: "Запускать AI Control Center при входе в Windows", from: "С", to: "До",
    security: "Безопасность", system: "Система", info: "Информация", warning: "Внимание", errorLevel: "Ошибка",
    trayOnClose: "Сворачивать в системный трей при закрытии окна", startHidden: "При входе запускать в трее",
    resumeBackground: "Продолжать разрешённую автоматизацию при входе", taskComplete: "Системные уведомления о завершении заданий",
    errors: "Системные уведомления об ошибках и подтверждениях", quotas: "Системные уведомления о квотах",
    checkpoints: "Системные уведомления о контрольных точках", devices: "Системные уведомления о подключении и отзыве устройств",
    doNotDisturb: "Не беспокоить", quiet: "Тихие часы", apply: "Применить тихие часы",
  },
};

export function useBackground() {
  const [view, setView] = useState<View>();
  const [failed, setFailed] = useState(false);
  const version = useRef(0);
  async function send(action: Action) {
    const request = ++version.current;
    try {
      const current = await invoke<View>("background", { action });
      if (version.current === request) { setView(current); setFailed(false); }
    } catch { if (version.current === request) setFailed(true); }
  }
  useEffect(() => {
    let active = true;
    const refresh = () => { if (active) void send({ op: "view" }); };
    const subscription = listen(event, refresh);
    void subscription.then(refresh, refresh);
    return () => { active = false; version.current += 1; void subscription.then((unlisten) => unlisten()).catch(() => undefined); };
  }, []);
  return { view, failed, send };
}
type Model = ReturnType<typeof useBackground>;

const time = (minute: number) => `${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`;
const minute = (text: string) => (Number(text.slice(0, 2)) * 60) + Number(text.slice(3, 5));

export function BackgroundSettings({ locale, model }: { locale: Locale; model: Model }) {
  const c = copy[locale];
  const prefs = model.view?.preferences;
  const [hours, setHours] = useState<Partial<Pick<Prefs, "quietFrom" | "quietUntil">>>({});
  if (!prefs) return model.failed ? <p role="alert">{c.error}</p> : null;
  const keys = ["trayOnClose", "startHidden", "resumeBackground", "taskComplete", "errors", "quotas", "checkpoints", "devices", "doNotDisturb"] as const;
  const save = (patch: Partial<Prefs>, autostart = model.view?.autostart ?? false) =>
    void model.send({ op: "preferences", preferences: { ...prefs, ...patch }, autostart });
  return <Panel className="scheduler-panel">
    <h2>{c.heading}</h2>
    {model.failed && <p role="alert">{c.error}</p>}
    <label><input type="checkbox" checked={model.view?.autostart ?? false} onChange={(e) => save({}, e.target.checked)} /> {c.autostart}</label>
    {keys.map((key) => <label key={key}><input type="checkbox" checked={prefs[key]} onChange={(e) => save({ [key]: e.target.checked })} /> {c[key]}</label>)}
    <form className="scheduler-actions" onSubmit={(e) => {
      e.preventDefault();
      const form = new FormData(e.currentTarget);
      save({ quiet: form.has("quiet"), ...hours });
    }}>
      <label><input name="quiet" type="checkbox" defaultChecked={prefs.quiet} /> {c.quiet}</label>
      <label>{c.from} <input type="time" required value={time(hours.quietFrom ?? prefs.quietFrom)} onChange={(e) => { if (e.target.value) setHours({ ...hours, quietFrom: minute(e.target.value) }); }} /></label>
      <label>{c.to} <input type="time" required value={time(hours.quietUntil ?? prefs.quietUntil)} onChange={(e) => { if (e.target.value) setHours({ ...hours, quietUntil: minute(e.target.value) }); }} /></label>
      <Button type="submit">{c.apply}</Button>
    </form>
  </Panel>;
}

export function NotificationCenter({ locale, model }: { locale: Locale; model: Model }) {
  const c = copy[locale];
  const [open, setOpen] = useState(false);
  const [category, setCategory] = useState("");
  const [severity, setSeverity] = useState("");
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLElement>(null);
  const close = () => { setOpen(false); trigger.current?.focus(); };
  useEffect(() => { if (open) panel.current?.focus(); }, [open]);
  const categories = { scheduler: "AI Scheduler", tasks: "AI Task Manager", timeline: "AI TimeMachine", connect: "AI Connect", security: c.security, system: c.system };
  const severities = { info: c.info, warning: c.warning, error: c.errorLevel };
  const unread = model.view?.unread ?? 0;
  const entries = model.view?.items.filter((item) => (!category || item.category === category) && (!severity || item.severity === severity)) ?? [];
  return <div className="notice-trigger" onKeyDown={(e) => { if (e.key === "Escape" && open) { e.stopPropagation(); close(); } }}>
    <Button ref={trigger} aria-label={`${c.center}, ${unread} ${c.unread}`} aria-expanded={open} aria-controls={open ? "notice-center" : undefined} variant="ghost" onClick={() => open ? close() : setOpen(true)}>
      <Bell size={18} aria-hidden="true" />{unread > 0 && <span>{unread}</span>}
    </Button>
    {open && <section ref={panel} tabIndex={-1} id="notice-center" aria-label={c.center} className="notice-center scheduler-panel">
      <h2>{c.center}</h2>
      {model.failed && <p role="alert">{c.error}</p>}
      <div className="scheduler-actions">
        <Button onClick={() => void model.send({ op: "readAll" })}>{c.allRead}</Button>
        <Button onClick={() => { if (window.confirm(c.confirm)) void model.send({ op: "clear" }); }}>{c.clear}</Button>
        <Button variant="ghost" onClick={close}>{c.close}</Button>
      </div>
      <div className="scheduler-actions">
        <label>{c.category} <select value={category} onChange={(e) => setCategory(e.target.value)}><option value="">{c.all}</option>{Object.entries(categories).map(([key, title]) => <option key={key} value={key}>{title}</option>)}</select></label>
        <label>{c.severity} <select value={severity} onChange={(e) => setSeverity(e.target.value)}><option value="">{c.all}</option>{Object.entries(severities).map(([key, title]) => <option key={key} value={key}>{title}</option>)}</select></label>
      </div>
      {entries.length === 0 ? <p>{c.empty}</p> : <ul>{entries.map((item) => <li className="scheduler-row" key={item.id}>
        <div>
          <strong>{noticeLabels[locale][item.kind]}</strong>
          <p className="scheduler-meta">{categories[item.category]} · {severities[item.severity]} · {new Date(item.at).toLocaleString(locale)}</p>
        </div>
        <div className="scheduler-actions">
          <a href={`#/${routes[item.category]}${item.job && item.category === "scheduler" ? `?job=${item.job}` : ""}`} onClick={() => { void model.send({ op:"read",id:item.id,read:true }); close(); }}>{c.open}</a>
          <Button variant="ghost" onClick={() => void model.send({ op:"read",id:item.id,read:!item.read })}>{item.read ? c.unreadAction : c.read}</Button>
          <Button variant="ghost" onClick={() => void model.send({ op:"remove",id:item.id })}>{c.remove}</Button>
        </div>
      </li>)}</ul>}
    </section>}
  </div>;
}

export function RecentNotices({ locale, model }: { locale: Locale; model: Model }) {
  const c = copy[locale];
  return <Panel className="scheduler-panel"><h2>{c.center}</h2>
    {model.view?.items.length ? <ul>{model.view.items.slice(0, 3).map((item) => <li key={item.id}>{noticeLabels[locale][item.kind]} · {new Date(item.at).toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" })}</li>)}</ul> : <p>{c.empty}</p>}
  </Panel>;
}
