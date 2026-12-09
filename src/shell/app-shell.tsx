import { lazy, Suspense, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  Blocks,
  CalendarClock,
  Fingerprint,
  Gamepad2,
  HeartPulse,
  History,
  LayoutDashboard,
  ListTodo,
  PanelLeftClose,
  PanelLeftOpen,
  ScanLine,
  Settings2,
  Smartphone,
  UsersRound,
  type LucideIcon,
} from "lucide-react";
import brandIcon from "../../branding/acc-icon.png";
import { version } from "../../src-tauri/tauri.conf.json";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import { Status } from "@/components/ui/status";
import {
  ConnectPage,
  ConnectSummary,
  useConnect,
} from "@/modules/connect/connect";
import { Dashboard } from "@/modules/dashboard/dashboard";
import { messages } from "@/modules/dashboard/messages";
import { SchedulerPage, SchedulerSummary } from "@/modules/scheduler/scheduler";
import { PassportPage } from "@/modules/passport/passport";
import { Settings } from "@/modules/settings/settings";
import { BackgroundSettings, NotificationCenter, RecentNotices, useBackground } from "@/modules/settings/background";
import { ProtectionSummary } from "@/modules/timeline/timeline";
import { TimeMachinePage } from "@/modules/timeline/timeline";
import { TaskManager, TaskSummary } from "@/modules/tasks/task-manager";
import { useApplication } from "@/state/use-application";
import { useTelemetry } from "@/state/use-telemetry";
import { useProviders } from "@/state/use-providers";
import { shellMessages } from "./messages";
import {
  sections,
  sectionFromHash,
  sectionHref,
  type Section,
} from "./navigation";

const DoctorPage = lazy(() => import("@/modules/doctor/doctor"));

const icons = {
  dashboard: LayoutDashboard,
  "task-manager": ListTodo,
  "time-machine": History,
  scheduler: CalendarClock,
  passport: Fingerprint,
  doctor: HeartPulse,
  guild: UsersRound,
  "game-mode": Gamepad2,
  capture: ScanLine,
  connect: Smartphone,
  extensions: Blocks,
  settings: Settings2,
} satisfies Record<Section, LucideIcon>;

const compact = window.matchMedia("(max-width: 860px)");
const readCompact = () => compact.matches;
const readSection = () => sectionFromHash(window.location.hash);

function watchCompact(change: () => void) {
  compact.addEventListener("change", change);
  return () => compact.removeEventListener("change", change);
}

function watchSection(change: () => void) {
  window.addEventListener("hashchange", change);
  return () => window.removeEventListener("hashchange", change);
}

export function AppShell() {
  const section = useSyncExternalStore(watchSection, readSection);
  const compactWindow = useSyncExternalStore(watchCompact, readCompact);
  const [sidebarOverride, setSidebarOverride] = useState<boolean>();
  const expanded = sidebarOverride ?? !compactWindow;
  const application = useApplication();
  const { locale, snapshot, connectionError } = application;
  const copy = shellMessages[locale];
  const applicationCopy = messages[locale];
  const interval = snapshot?.intervalSeconds ?? 2;
  const telemetry = useTelemetry(interval);
  const providers = useProviders();
  const connect = useConnect();
  const background = useBackground();
  const main = useRef<HTMLElement>(null);
  const title = useRef<HTMLHeadingElement>(null);
  const previous = useRef(section);
  const SectionIcon = icons[section];
  const ToggleIcon = expanded ? PanelLeftClose : PanelLeftOpen;
  const toggleLabel = expanded ? copy.collapse : copy.expand;

  useEffect(() => {
    let active = true;
    const subscription = listen<Section>("acc://app/route", ({ payload }) => {
      if (active && sections.includes(payload)) window.location.hash = sectionHref(payload);
    });
    return () => { active = false; void subscription.then((unlisten) => unlisten()).catch(() => undefined); };
  }, []);

  useEffect(() => {
    if (previous.current !== section) {
      previous.current = section;
      main.current?.scrollTo(0, 0);
      title.current?.focus({ preventScroll: true });
    }
  }, [section]);

  const bridgeText = connectionError
    ? applicationCopy.unavailable
    : snapshot
      ? applicationCopy.ready
      : applicationCopy.connecting;

  return (
    <div
      className="app-shell"
      data-sidebar={expanded ? "expanded" : "collapsed"}
    >
      <Button className="skip-link" onClick={() => title.current?.focus()}>
        {copy.skip}
      </Button>
      <aside className="sidebar">
        <div className="sidebar-brand">
          <img
            className="brand-mark"
            src={brandIcon}
            width={32}
            height={32}
            alt=""
          />
          <span className="rail-label">AI Control Center</span>
        </div>
        <nav
          id="primary-navigation"
          className="sidebar-nav"
          aria-label={copy.navigation}
        >
          <p className="rail-label group-label">{copy.workspace}</p>
          <ul>
            {sections
              .filter((item) => item !== "settings")
              .map((item) => {
                const Icon = icons[item];
                return (
                  <li key={item}>
                    <a
                      className="rail-link"
                      href={sectionHref(item)}
                      aria-current={section === item ? "page" : undefined}
                      aria-label={copy.sections[item]}
                      title={!expanded ? copy.sections[item] : undefined}
                    >
                      <Icon size={17} aria-hidden="true" />
                      <span className="rail-label">{copy.sections[item]}</span>
                    </a>
                  </li>
                );
              })}
          </ul>
          <div className="sidebar-settings">
            <a
              className="rail-link"
              href={sectionHref("settings")}
              aria-current={section === "settings" ? "page" : undefined}
              aria-label={copy.sections.settings}
              title={!expanded ? copy.sections.settings : undefined}
            >
              <Settings2 size={17} aria-hidden="true" />
              <span className="rail-label">{copy.sections.settings}</span>
            </a>
          </div>
        </nav>
        <div
          className="sidebar-version"
          aria-label={copy.version}
          title={copy.version}
        >
          <span className="rail-label">{copy.version}</span>
          <span className="version-number">v{version}</span>
        </div>
      </aside>
      <header className="toolbar">
        <Button
          type="button"
          variant="ghost"
          className="toolbar-toggle"
          aria-label={toggleLabel}
          title={toggleLabel}
          aria-controls="primary-navigation"
          aria-expanded={expanded}
          onClick={() => setSidebarOverride(!expanded)}
        >
          <ToggleIcon size={19} aria-hidden="true" />
        </Button>
        <span className="toolbar-section">
          <SectionIcon size={16} aria-hidden="true" />
          {copy.sections[section]}
        </span>
        <NotificationCenter locale={locale} model={background} />
        <Status
          tone={connectionError ? "danger" : snapshot ? "success" : "neutral"}
        >
          {bridgeText}
        </Status>
      </header>
      <main id="workspace" className="workspace" ref={main}>
        <div className="page">
          <header className="page-header">
            <h1 tabIndex={-1} ref={title}>
              {copy.sections[section]}
            </h1>
          </header>
          {section === "dashboard" ? (
            <Dashboard
              locale={locale}
              interval={interval}
              {...telemetry}
              connectSummary={
                <ConnectSummary locale={locale} status={connect.status} />
              }
              summary={
                <>
                  <TaskSummary locale={locale} snapshot={providers.snapshot} />
                  <SchedulerSummary locale={locale} />
                  <RecentNotices locale={locale} model={background} />
                  <ProtectionSummary locale={locale} />
                </>
              }
            />
          ) : section === "task-manager" ? (
            <TaskManager locale={locale} feed={providers} />
          ) : section === "connect" ? (
            <ConnectPage locale={locale} connect={connect} />
          ) : section === "time-machine" ? (
            <TimeMachinePage locale={locale} />
          ) : section === "scheduler" ? (
            <SchedulerPage locale={locale} />
          ) : section === "passport" ? (
            <PassportPage locale={locale} />
          ) : section === "doctor" ? (
            <Suspense fallback={null}><DoctorPage locale={locale} /></Suspense>
          ) : section === "settings" ? (
            <div className="scheduler-layout">
              <Settings application={application} />
              <BackgroundSettings locale={locale} model={background} />
            </div>
          ) : (
            <Panel className="future-page">
              <SectionIcon size={26} aria-hidden="true" />
              <div>
                <h2>{copy.developing}</h2>
                <p>{copy.developingDetail}</p>
              </div>
            </Panel>
          )}
        </div>
      </main>
    </div>
  );
}
