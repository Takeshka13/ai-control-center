import { formatBytes } from "@/lib/bytes";
import { noticeLabels } from "@/lib/notice-labels";
import "@fontsource-variable/inter";
import "@/index.css";
import "./mobile.css";
import { Activity, Bot, Expand, List, Minimize, Settings2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { Button } from "@/components/ui/button";
import { Status } from "@/components/ui/status";
import { isTheme, themeIds, themeLabel, type Theme } from "@/themes/registry";
import { useTheme } from "@/themes/use-theme";
import {
  isStale,
  readPairingCode,
  type Agent,
  type Tokens,
  type Tool,
} from "./connection";
import { shortRequest, useMonitor } from "./use-monitor";

const translations = {
  en: {
    overview: "Overview",
    agents: "Agents",
    events: "Events",
    settings: "Connection",
    encrypted:
      "This network connection uses unencrypted HTTP. Anyone able to intercept traffic may view data, alter the page, or steal the session.",
    https: "This connection is in a secure browser context.",
    consent: "Continue and request pairing",
    scan: "Open AI Connect on the PC and scan a new pairing QR code.",
    check: "Waiting for approval. Match this number on the PC.",
    pairFailed: "Pairing failed or expired. Scan a new QR code.",
    checking: "Checking session",
    live: "Connected",
    lost: "Connection lost",
    connecting: "Connecting",
    stale: "Data is stale. Last known values are shown.",
    waiting: "Waiting for a fresh measurement.",
    missing: "Unavailable",
    limited:
      "Read-only monitoring. Project names, prompts, and secrets are excluded.",
    last: "Last measurement",
    tools: "AI tools",
    none: "No confirmed events yet.",
    noTools: "No AI tools detected.",
    noAgents: "No agent details available.",
    child: "Child agent",
    root: "Codex session",
    sessions: "Active / observed sessions",
    quota: "Quota",
    used: "used",
    reset: "Resets",
    observed: "Recorded",
    tokens: "Tokens",
    input: "Input",
    cached: "Cached input",
    output: "Output",
    total: "Total",
    language: "Language",
    theme: "Theme",
    full: "Full screen",
    exit: "Exit full screen",
    install: "Use the browser install menu if available.",
    httpInstall:
      "Browser installation requires HTTPS or another supported secure local context.",
    server: "PC address",
    task_started: "Task started",
    task_finished: "Task completed",
    task_error: "Task error",
    state_changed: "State changed",
    mcp_finished: "MCP call completed",
    mcp_error: "MCP call failed",
    unavailable: "Unavailable",
    unknown: "Unknown",
    installed: "Installed",
    running: "Running",
    idle: "Idle",
    active: "Active",
    error: "Error",
  },
  ru: {
    overview: "Обзор",
    agents: "Агенты",
    events: "События",
    settings: "Подключение",
    encrypted:
      "Соединение использует HTTP без шифрования. Перехват трафика позволяет читать данные, подменять страницу и красть сессию.",
    https: "Браузер считает контекст соединения защищённым.",
    consent: "Продолжить и запросить сопряжение",
    scan: "Откройте AI Connect на ПК и отсканируйте новый QR-код.",
    check: "Ожидаем подтверждения. Сверьте этот номер на ПК.",
    pairFailed:
      "Запрос отклонён, недействителен или просрочен. Отсканируйте новый QR-код.",
    checking: "Проверка сессии",
    live: "Подключено",
    lost: "Связь потеряна",
    connecting: "Подключение",
    stale: "Данные устарели. Показаны последние известные значения.",
    waiting: "Ожидание свежего измерения.",
    missing: "Недоступно",
    limited: "Только мониторинг. Имена проектов, промпты и секреты исключены.",
    last: "Последнее измерение",
    tools: "ИИ-инструменты",
    none: "Подтверждённых событий пока нет.",
    noTools: "ИИ-инструменты не обнаружены.",
    noAgents: "Сведения об агентах недоступны.",
    child: "Дочерний агент",
    root: "Сессия Codex",
    sessions: "Активные / обнаруженные сессии",
    quota: "Квота",
    used: "использовано",
    reset: "Сброс",
    observed: "Зафиксировано",
    tokens: "Токены",
    input: "Вход",
    cached: "Кэшированный вход",
    output: "Выход",
    total: "Всего",
    language: "Язык",
    theme: "Тема",
    full: "На весь экран",
    exit: "Выйти из полноэкранного режима",
    install: "Установите через меню браузера, если доступно.",
    httpInstall:
      "Установка через браузер требует HTTPS или другого поддерживаемого защищённого контекста.",
    server: "Адрес ПК",
    task_started: "Задача началась",
    task_finished: "Задача завершилась",
    task_error: "Ошибка задачи",
    state_changed: "Состояние изменилось",
    mcp_finished: "MCP-вызов завершился",
    mcp_error: "Ошибка MCP-вызова",
    unavailable: "Недоступно",
    unknown: "Неизвестно",
    installed: "Установлен",
    running: "Запущен",
    idle: "Ожидание",
    active: "Активен",
    error: "Ошибка",
  },
};
type Locale = keyof typeof translations;
type Copy = (typeof translations)[Locale];
const tabs = {
  overview: Activity,
  agents: Bot,
  events: List,
  settings: Settings2,
};
type Tab = keyof typeof tabs;
const names: Record<string, string> = {
  "codex-cli": "Codex CLI",
  "codex-vscode": "Codex for VS Code",
  "claude-code": "Claude Code",
  "gemini-cli": "Gemini CLI",
  ollama: "Ollama",
  "open-code": "OpenCode",
  cline: "Cline",
  "free-llm-api": "FreeLLMAPI",
};
const invite = readPairingCode(location.hash);
if (location.hash) history.replaceState(null, "", location.pathname);
window.addEventListener("hashchange", () => {
  // A new pairing in the same tab must discard the previous stream and pending claim.
  if (readPairingCode(location.hash)) window.location.reload();
});
const secure = location.protocol === "https:";
if (window.isSecureContext && "serviceWorker" in navigator) {
  void navigator.serviceWorker.register("/sw.js").catch(() => undefined);
}

function pref(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function savePref(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* browser storage is optional */
  }
}

function value<T>(
  metric?: { status: "available"; value: T } | { status: "unavailable" },
) {
  return metric?.status === "available" ? metric.value : undefined;
}

function status(c: Copy, wire: string) {
  return wire === "stale" ? c.stale : (c[wire as keyof Copy] ?? c.unknown);
}

function TokenDetails({
  tokens,
  c,
  number,
}: {
  tokens: Tokens;
  c: Copy;
  number: Intl.NumberFormat;
}) {
  return (
    <dl className="mobile-facts">
      {(["input", "cachedInput", "output", "total"] as const).map((field) => (
        <div key={field}>
          <dt>{c[field === "cachedInput" ? "cached" : field]}</dt>
          <dd>
            {tokens[field] == null ? c.missing : number.format(tokens[field])}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function AgentTree({
  agents,
  c,
  number,
  child = false,
}: {
  agents: Agent[];
  c: Copy;
  number: Intl.NumberFormat;
  child?: boolean;
}) {
  if (!agents.length) return null;
  return (
    <ul className={child ? "mobile-tree mobile-tree-child" : "mobile-tree"}>
      {agents.map((agent, index) => (
        <li key={index}>
          <strong>{child ? c.child : c.root}</strong> ·{" "}
          {status(c, agent.status)}
          {agent.model && <div>{agent.model}</div>}
          {agent.tokens && (
            <TokenDetails tokens={agent.tokens} c={c} number={number} />
          )}
          <AgentTree agents={agent.children} c={c} number={number} child />
        </li>
      ))}
    </ul>
  );
}

function ToolCard({
  tool,
  c,
  number,
  date,
}: {
  tool: Tool;
  c: Copy;
  number: Intl.NumberFormat;
  date: Intl.DateTimeFormat;
}) {
  const state =
    tool.taskStatus === "unknown" || tool.taskStatus === "unavailable"
      ? tool.processStatus
      : tool.taskStatus;
  const displayState =
    state === "unavailable" && tool.installation === "installed"
      ? "installed"
      : state;
  return (
    <article className="mobile-card">
      <h3>{names[tool.id] ?? tool.id}</h3>
      <Status
        tone={
          displayState === "active" || displayState === "running"
            ? "success"
            : "neutral"
        }
      >
        {status(c, displayState)}
      </Status>
      <p>
        {c.sessions} · {tool.activeSessions ?? "—"} / {tool.sessionCount ?? "—"}
      </p>
      <div>
        {c.quota} · {!tool.quota && c.missing}
        {tool.quota && (
          <ul>
            {[tool.quota.primary, tool.quota.secondary].map(
              (window, index) =>
                window && (
                  <li key={index}>
                    {window.usedPercent == null
                      ? c.missing
                      : `${number.format(window.usedPercent)}% ${c.used}`}
                    {window.resetsAt != null &&
                      ` · ${c.reset} ${date.format(window.resetsAt)}`}
                  </li>
                ),
            )}
          </ul>
        )}
        {tool.quota && (
          <p>
            {c.observed} {date.format(tool.quota.observedAt)}
          </p>
        )}
      </div>
    </article>
  );
}

const schedulerCopy = {
  en: {
    title: "AI Scheduler",
    modes: { manual: "Manual", automatic: "Automatic", night: "Night automation window", paused: "Paused", unavailable: "Unavailable" },
    counts: { queued: "Queued", running: "Running", completed: "Completed", failed: "Errors" },
  },
  ru: {
    title: "Планировщик ИИ",
    modes: { manual: "Ручной режим", automatic: "Автоматический режим", night: "Окно ночной автоматизации", paused: "На паузе", unavailable: "Недоступен" },
    counts: { queued: "В очереди", running: "Выполняются", completed: "Завершены", failed: "Ошибки" },
  },
};

function App() {
  const [locale, setLocale] = useState<Locale>(() => {
    const saved = pref("acc-language");
    return saved === "ru" ||
      (!saved && navigator.language.toLowerCase().startsWith("ru"))
      ? "ru"
      : "en";
  });
  const [theme, setTheme] = useState<Theme>(() => {
    const saved = pref("acc-theme");
    return isTheme(saved) ? saved : "dark";
  });
  useTheme(theme);
  const [mode, setMode] = useState<"checking" | "pair" | "monitor">("checking");
  const [claim, setClaim] = useState<string>();
  const [verification, setVerification] = useState<string>();
  const [pairError, setPairError] = useState(false);
  const [usedInvite, setUsedInvite] = useState(false);
  const [tab, setTab] = useState<Tab>("overview");
  const [kiosk, setKiosk] = useState(false);
  const c = translations[locale];
  const scheduler = schedulerCopy[locale];
  const expire = useCallback(() => {
    setUsedInvite(true);
    setMode("pair");
  }, []);
  const { frame, state, lostAt, serverNow } = useMonitor(
    mode === "monitor",
    expire,
  );
  const number = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 });
  const date = new Intl.DateTimeFormat(locale, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
  const measuredAt = value(frame?.system?.measuredAtUnixMs);
  const present =
    state === "live" &&
    !isStale(measuredAt, serverNow, frame?.intervalSeconds ?? 2);
  const tools =
    frame?.providers?.tools.filter(
      (tool) =>
        tool.installation === "installed" ||
        tool.processStatus === "running" ||
        (tool.sessionCount ?? 0) > 0,
    ) ?? [];
  const percent = (metric?: number) =>
    metric == null ? c.missing : `${number.format(metric)}%`;
  const capacity = (used?: number, total?: number) =>
    used == null || total == null
      ? c.missing
      : `${formatBytes(used, locale)} / ${formatBytes(total, locale)}`;

  useEffect(() => {
    document.documentElement.lang = locale;
    savePref("acc-language", locale);
    savePref("acc-theme", theme);
  }, [theme, locale]);

  useEffect(() => {
    const controller = new AbortController();
    void shortRequest("session", controller.signal).then(
      (response) => {
        if (!controller.signal.aborted)
          setMode(invite || !response.ok ? "pair" : "monitor");
      },
      () => {
        if (!controller.signal.aborted) setMode("pair");
      },
    );
    return () => controller.abort();
  }, []);

  useEffect(() => {
    if (!claim) return;
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    const until = performance.now() + 120_000;
    async function poll() {
      try {
        const response = await shortRequest("claim", controller.signal, {
          claim,
        });
        if (controller.signal.aborted) return;
        if (response.status === 202 && performance.now() < until) {
          timer = setTimeout(poll, 1200);
          return;
        }
        if (!response.ok || response.status === 202)
          throw new Error("Pairing ended");
        setMode("monitor");
      } catch {
        if (!controller.signal.aborted) setPairError(true);
      }
      if (!controller.signal.aborted) {
        setClaim(undefined);
        setVerification(undefined);
      }
    }
    void poll();
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [claim]);

  async function pair() {
    setUsedInvite(true);
    try {
      const response = await shortRequest("pair", undefined, { code: invite });
      if (!response.ok) throw new Error("Pairing rejected");
      const result = response.body as {
        claim?: string;
        verification?: string;
      } | null;
      if (
        typeof result?.claim !== "string" ||
        typeof result.verification !== "string"
      )
        throw new Error("Invalid pairing");
      setVerification(result.verification);
      setClaim(result.claim);
    } catch {
      setPairError(true);
    }
  }

  async function toggleKiosk() {
    if (kiosk) {
      if (document.fullscreenElement)
        await document.exitFullscreen().catch(() => undefined);
      setKiosk(false);
    } else {
      setTab("overview");
      setKiosk(true);
      await document.documentElement
        .requestFullscreen?.()
        .catch(() => undefined);
    }
  }

  const language = (
    <label>
      {c.language}
      <select
        value={locale}
        onChange={(event) =>
          setLocale(event.currentTarget.value === "ru" ? "ru" : "en")
        }
      >
        <option value="en">English</option>
        <option value="ru">Русский</option>
      </select>
    </label>
  );
  const gpu = value(frame?.system?.gpus);
  return (
    <div className="mobile-shell" data-kiosk={kiosk}>
      <header className="mobile-header">
        <div>
          <Activity size={21} aria-hidden="true" />
          <h1>AI Connect</h1>
        </div>
        {mode === "monitor" && (
          <Button
            variant="ghost"
            className="mobile-action"
            aria-label={kiosk ? c.exit : c.full}
            title={kiosk ? c.exit : c.full}
            onClick={() => void toggleKiosk()}
          >
            {kiosk ? <Minimize size={20} /> : <Expand size={20} />}
          </Button>
        )}
      </header>
      {mode !== "monitor" ? (
        <main className="mobile-card mobile-pair">
          {language}
          <p className="mobile-warning">{secure ? c.https : c.encrypted}</p>
          {mode === "checking" ? (
            <p role="status">{c.checking}</p>
          ) : verification ? (
            <div role="status">
              <p>{c.check}</p>
              <strong className="mobile-verification">{verification}</strong>
            </div>
          ) : pairError ? (
            <p role="alert">{c.pairFailed}</p>
          ) : invite && !usedInvite ? (
            <Button className="mobile-action" onClick={() => void pair()}>
              {c.consent}
            </Button>
          ) : (
            <p>{c.scan}</p>
          )}
        </main>
      ) : (
        <>
          {!kiosk && (
            <nav className="mobile-nav" aria-label="AI Connect">
              {(Object.keys(tabs) as Tab[]).map((id) => {
                const Icon = tabs[id];
                return (
                  <button
                    key={id}
                    type="button"
                    onClick={() => setTab(id)}
                    aria-current={tab === id ? "page" : undefined}
                  >
                    <Icon size={17} aria-hidden="true" />
                    {c[id]}
                  </button>
                );
              })}
            </nav>
          )}
          <main className="mobile-main">
            <div className="mobile-strip">
              <Status
                tone={
                  state === "lost" ? "danger" : present ? "success" : "neutral"
                }
              >
                {c[state]}
              </Status>
              <span>
                {c.last} ·{" "}
                {measuredAt === undefined ? c.missing : date.format(measuredAt)}
              </span>
            </div>
            {!present && (
              <p className="mobile-warning" role="status">
                {frame?.system ? c.stale : c.waiting}
              </p>
            )}
            {tab === "overview" && (
              <>
                <div className="mobile-grid resources">
                  <article className="mobile-card">
                    <h2>CPU</h2>
                    <strong>
                      {percent(value(frame?.system?.cpuUsagePercent))}
                    </strong>
                  </article>
                  <article className="mobile-card">
                    <h2>RAM</h2>
                    <strong>
                      {capacity(
                        value(frame?.system?.memory.usedBytes),
                        value(frame?.system?.memory.totalBytes),
                      )}
                    </strong>
                  </article>
                  <article className="mobile-card">
                    <h2>GPU</h2>
                    {gpu?.length ? (
                      gpu.map((item, index) => (
                        <strong key={index}>
                          {gpu.length > 1 && `#${index + 1} · `}
                          {percent(value(item.usagePercent))}
                        </strong>
                      ))
                    ) : (
                      <strong>{c.missing}</strong>
                    )}
                  </article>
                  <article className="mobile-card">
                    <h2>VRAM</h2>
                    {gpu?.length ? (
                      gpu.map((item, index) => (
                        <strong key={index}>
                          {gpu.length > 1 && `#${index + 1} · `}
                          {capacity(
                            value(item.vramUsedBytes),
                            value(item.vramTotalBytes),
                          )}
                        </strong>
                      ))
                    ) : (
                      <strong>{c.missing}</strong>
                    )}
                  </article>
                </div>
                {frame?.scheduler && (
                  <article className="mobile-card">
                    <h2>{scheduler.title}</h2>
                    <p>{present ? scheduler.modes[frame.scheduler.status] : c.stale}</p>
                    <dl>
                      {(["queued", "running", "completed", "failed"] as const).map((key) => (
                        <div key={key}><dt>{scheduler.counts[key]}</dt><dd>{present && frame.scheduler ? number.format(frame.scheduler[key]) : "—"}</dd></div>
                      ))}
                    </dl>
                  </article>
                )}
                {frame?.passport && (
                  <article className="mobile-card">
                    <h2>AI Passport</h2>
                    <dl>
                      <div><dt>{locale === "ru" ? "Паспорта" : "Passports"}</dt><dd>{present ? number.format(frame.passport.passports) : "—"}</dd></div>
                      <div><dt>{locale === "ru" ? "Актуальные записи" : "Current entries"}</dt><dd>{present ? number.format(frame.passport.activeEntries) : "—"}</dd></div>
                      <div><dt>{locale === "ru" ? "На проверке" : "Needs review"}</dt><dd>{present ? number.format(frame.passport.reviewEntries) : "—"}</dd></div>
                    </dl>
                    <p>{present && frame.passport.updatedAt ? date.format(frame.passport.updatedAt) : present ? c.missing : c.stale}</p>
                  </article>
                )}
                {frame?.doctor && (
                  <article className="mobile-card">
                    <h2>AI Doctor</h2>
                    <p>{!present ? c.stale : frame.doctor.attention
                      ? (locale === "ru" ? "Требуется внимание" : "Needs attention")
                      : frame.doctor.status === "healthy"
                        ? (locale === "ru" ? "Проверки пройдены" : "Checks passed")
                        : (locale === "ru" ? "Проверка неполная" : "Incomplete coverage")}</p>
                    <dl>
                      <div><dt>{locale === "ru" ? "Предупреждения" : "Warnings"}</dt><dd>{present ? number.format(frame.doctor.warnings) : "—"}</dd></div>
                      <div><dt>{locale === "ru" ? "Ошибки" : "Errors"}</dt><dd>{present ? number.format(frame.doctor.errors) : "—"}</dd></div>
                    </dl>
                    {present && <p>{date.format(frame.doctor.checkedAt)}</p>}
                  </article>
                )}
                <h2>{c.tools}</h2>
                <div className="mobile-grid">
                  {tools.length ? (
                    tools.map((tool) => (
                      <ToolCard
                        key={tool.id}
                        tool={tool}
                        c={c}
                        number={number}
                        date={date}
                      />
                    ))
                  ) : (
                    <p>{frame?.providers ? c.noTools : c.missing}</p>
                  )}
                </div>
              </>
            )}
            {tab === "agents" && (
              <div className="mobile-grid">
                {tools
                  .filter(
                    (tool) => tool.id.startsWith("codex") || tool.serviceUsage,
                  )
                  .map((tool) => (
                    <article className="mobile-card" key={tool.id}>
                      <h2>{names[tool.id] ?? tool.id}</h2>
                      {tool.observedSessionUsage && (
                        <>
                          <h3>{c.tokens}</h3>
                          <TokenDetails
                            tokens={tool.observedSessionUsage}
                            c={c}
                            number={number}
                          />
                          {tool.observedUsageAt != null && (
                            <p>
                              {c.observed} {date.format(tool.observedUsageAt)}
                            </p>
                          )}
                        </>
                      )}
                      {tool.serviceUsage && (
                        <>
                          <h3>{c.tokens}</h3>
                          <TokenDetails
                            tokens={{
                              input: tool.serviceUsage.inputTokens,
                              output: tool.serviceUsage.outputTokens,
                              cachedInput: null,
                              total: null,
                            }}
                            c={c}
                            number={number}
                          />
                          <p>
                            {c.observed}{" "}
                            {date.format(tool.serviceUsage.observedAt)}
                          </p>
                        </>
                      )}
                      {tool.agents?.length ? (
                        <AgentTree agents={tool.agents} c={c} number={number} />
                      ) : (
                        <p>{c.noAgents}</p>
                      )}
                    </article>
                  ))}
                {!tools.some(
                  (tool) => tool.id.startsWith("codex") || tool.serviceUsage,
                ) && <p>{c.noAgents}</p>}
              </div>
            )}
            {tab === "events" && (
              <ol className="mobile-card mobile-tree">
                {lostAt !== undefined && (
                  <li>
                    {date.format(lostAt)} · {c.lost}
                  </li>
                )}
                {frame?.events
                  .slice()
                  .reverse()
                  .map((event) => (
                    <li key={event.id}>
                      <time>{date.format(event.at)}</time> ·{" "}
                      {names[event.tool] ?? event.tool} ·{" "}
                      {c[event.kind as keyof Copy] ?? c.unknown}
                    </li>
                  ))}
                {frame?.notices?.slice().reverse().map((notice) => (
                  <li key={`notice-${notice.id}`}><time>{date.format(notice.at)}</time> · {noticeLabels[locale][notice.kind]}</li>
                ))}
                {!frame?.events.length && !frame?.notices?.length && lostAt === undefined && (
                  <li>{c.none}</li>
                )}
              </ol>
            )}
            {tab === "settings" && (
              <section className="mobile-card mobile-pair">
                {language}
                <label>
                  {c.theme}
                  <select
                    value={theme}
                    onChange={({ currentTarget: { value } }) => {
                      if (isTheme(value)) setTheme(value);
                    }}
                  >
                    {themeIds.map((id) => (
                      <option key={id} value={id}>
                        {themeLabel(id, locale)}
                      </option>
                    ))}
                  </select>
                </label>
                <p>
                  {c.server} · <code>{location.host}</code>
                </p>
                <p className="mobile-warning">
                  {secure ? c.https : c.encrypted}
                </p>
                <p>{c.limited}</p>
                <p>{window.isSecureContext ? c.install : c.httpInstall}</p>
              </section>
            )}
          </main>
        </>
      )}
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
