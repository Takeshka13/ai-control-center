import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import { emptyEntry, passport, passportError } from "@/modules/passport/model";
import { sectionHref, type Section } from "@/shell/navigation";
import type { Locale } from "@/state/snapshot";
import {
  advice,
  date,
  evidence,
  ms,
  possibleCause,
  renderReport,
  statusLabels,
  type Check,
  type Format,
  type Health,
  type Report,
} from "./rules";

type Target = {
  address: string;
  port: number;
  path: string | null;
  freeLlmApi: boolean;
};
type Run = { report: Report; targets: Target[]; historySaved: boolean };
type Project = { id: string; name: string };
const command = <T,>(op: string, fields: Record<string, unknown> = {}) =>
  invoke<T>("ai_doctor", { input: { op, ...fields } });
const categories = [
  "all",
  "tools",
  "mcp",
  "providers",
  "application",
  "performance",
] as const;
const labels = {
  en: {
    intro:
      "Find what is failing and what to try next. Checks run locally when requested.",
    run: "Run diagnostics",
    tools: "AI tools",
    mcp: "Check MCP",
    providers: "Check providers",
    application: "AI Control Center",
    performance: "Performance",
    healthy: "Healthy",
    warning: "Warnings",
    error: "Errors",
    unknown: "Unknown",
    skipped: "Skipped or missing",
    untested:
      "No diagnostics have been run. Start with a full check or select the area that is giving you trouble.",
    checked: "Last result",
    details: "Technical details",
    cancel: "Cancel",
    cancelled: "Check cancelled.",
    busy: "Checking…",
    history: "History",
    clear: "Clear history",
    confirmClear: "Delete all local diagnostic reports?",
    emptyHistory: "No saved reports in the last 30 days.",
    historyError: "Diagnostic history is unavailable.",
    storage: "This result could not be saved to local history.",
    integrity: "Check SQLite integrity",
    config: "Choose MCP configuration",
    logs: "Analyze a local log",
    logType: "Log source",
    consentProbe:
      "I approve one TCP connection to the selected loopback address. No process starts and no request data is sent.",
    probe: "Check local connection",
    protocol: "Check MCP protocol",
    consentProtocol:
      "Allow read-only HTTP discovery on this address. Doctor may request the tool list and close its own legacy session.",
    export: "Review report for AI",
    report: "Diagnostic report",
    copy: "Copy report for AI",
    file: "Save report",
    review: "I reviewed the exact report and approve the selected action.",
    private: "Save to AI Passport",
    privateHint: "The entry is private and marked for review.",
    project: "Select a project",
    known: "Known Issues",
    solutions: "Solutions",
    saved: "Action completed.",
    source: "Source",
    duration: "Time",
    repeats: "Occurrences",
    first: "First seen",
    last: "Last seen",
    runId: "Scheduler run",
    version: "Version",
    model: "Observed model",
    rule: "Diagnostic rule",
    verify:
      "After making the change, repeat this check and compare the result.",
    cause: "Possible cause",
    severity: "Importance",
    high: "High",
    medium: "Medium",
    info: "Info",
    every: "All",
    search: "Search findings",
    noMatches: "No findings match these filters.",
    failed:
      "The check could not finish. Confirm the selected file is local, supported and readable, then try again.",
    exists: "A report with this name already exists in the selected folder.",
    open: "Open module",
    change: "Changed since the preceding report",
  },
  ru: {
    intro:
      "Узнайте, что мешает работе и что проверить дальше. Диагностика запускается локально по вашему запросу.",
    run: "Запустить диагностику",
    tools: "ИИ-инструменты",
    mcp: "Проверить MCP",
    providers: "Провайдеры",
    application: "AI Control Center",
    performance: "Производительность",
    healthy: "Норма",
    warning: "Предупреждения",
    error: "Ошибки",
    unknown: "Неизвестно",
    skipped: "Пропущено или отсутствует",
    untested:
      "Диагностика ещё не проводилась. Запустите полную проверку или выберите раздел, где возникла проблема.",
    checked: "Последний результат",
    details: "Технические детали",
    cancel: "Отменить",
    cancelled: "Проверка отменена.",
    busy: "Идёт проверка…",
    history: "История",
    clear: "Очистить историю",
    confirmClear: "Удалить все локальные диагностические отчёты?",
    emptyHistory: "За последние 30 дней отчётов нет.",
    historyError: "История диагностики недоступна.",
    storage: "Этот результат не удалось сохранить в локальной истории.",
    integrity: "Проверить целостность SQLite",
    config: "Выбрать конфигурацию MCP",
    logs: "Проанализировать журнал",
    logType: "Источник журнала",
    consentProbe:
      "Разрешаю одно TCP-соединение с выбранным адресом на этом ПК. Процессы не запускаются, данные запроса не отправляются.",
    probe: "Проверить локальное подключение",
    protocol: "Проверить протокол MCP",
    consentProtocol:
      "Разрешаю обнаружение MCP по HTTP по этому адресу. Doctor может запросить список инструментов и закрыть созданную им сессию старого протокола.",
    export: "Проверить отчёт для нейросети",
    report: "Диагностический отчёт",
    copy: "Скопировать отчёт для нейросети",
    file: "Сохранить отчёт",
    review:
      "Я проверил точное содержимое отчёта и разрешаю выбранное действие.",
    private: "Сохранить в AI Passport",
    privateHint: "Запись останется приватной и будет помечена для проверки.",
    project: "Выберите проект",
    known: "Известные проблемы",
    solutions: "Решения",
    saved: "Действие выполнено.",
    source: "Источник",
    duration: "Время",
    repeats: "Повторения",
    first: "Первое появление",
    last: "Последнее появление",
    runId: "Запуск Scheduler",
    version: "Версия",
    model: "Наблюдавшаяся модель",
    rule: "Диагностическое правило",
    verify: "После изменения повторите проверку и сравните результат.",
    cause: "Возможная причина",
    severity: "Важность",
    high: "Высокая",
    medium: "Средняя",
    info: "Информация",
    every: "Все",
    search: "Поиск по результатам",
    noMatches: "Нет результатов для выбранных фильтров.",
    failed:
      "Проверка не завершилась. Убедитесь, что выбранный файл локальный, поддерживается и доступен для чтения, затем повторите её.",
    exists: "В выбранной папке уже есть отчёт с таким именем.",
    open: "Открыть модуль",
    change: "Изменилось с предыдущего отчёта",
  },
};

const links: Partial<Record<Check["rule"], Section>> = {
  tool: "task-manager",
  routing: "task-manager",
  evidence: "task-manager",
  telemetry: "dashboard",
  gpu: "dashboard",
  scheduler: "scheduler",
  quotaUnknown: "scheduler",
  quotaAvailable: "scheduler",
  quotaExhausted: "scheduler",
  contextChanged: "scheduler",
  approval: "scheduler",
  interrupted: "scheduler",
  checkpoint: "time-machine",
  passport: "passport",
  timeline: "time-machine",
  connect: "connect",
  port: "connect",
};
const sources = {
  en: {
    config: "Local configuration",
    log: "Selected log",
    tcp: "Local TCP connection",
    mcpHttp: "Local Streamable HTTP",
    providers: "AI Task Manager",
    scheduler: "AI Scheduler",
    telemetry: "System telemetry",
    timeline: "AI TimeMachine",
    sqlite: "SQLite",
    native: "Current native window",
    connect: "AI Connect",
  },
  ru: {
    config: "Локальная конфигурация",
    log: "Выбранный журнал",
    tcp: "Локальное TCP-соединение",
    mcpHttp: "Локальный Streamable HTTP",
    providers: "AI Task Manager",
    scheduler: "AI Scheduler",
    telemetry: "Системная телеметрия",
    timeline: "AI TimeMachine",
    sqlite: "SQLite",
    native: "Текущее окно приложения",
    connect: "AI Connect",
  },
};

function overall(report: Report): Health {
  const statuses = report.checks
    .filter(
      (check) =>
        check.status !== "notChecked" ||
        (check.rule !== "mcpToolList" && check.rule !== "mcpToolRun"),
    )
    .map((check) => check.status);
  return (
    (["error", "warning", "unknown", "notChecked", "healthy"] as const).find(
      (status) => statuses.includes(status),
    ) ?? "notChecked"
  );
}

export default function DoctorPage({ locale }: { locale: Locale }) {
  const c = labels[locale];
  const [report, setReport] = useState<Report>();
  const [targets, setTargets] = useState<Target[]>([]);
  const [target, setTarget] = useState(0);
  const [consent, setConsent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const [history, setHistory] = useState<Report[]>();
  const [format, setFormat] = useState<Format>();
  const [review, setReview] = useState(false);
  const [config, setConfig] = useState("codex");
  const [logTool, setLogTool] = useState("freeLlmApi");
  const [query, setQuery] = useState("");
  const [severity, setSeverity] = useState("");
  const [subject, setSubject] = useState("");
  const [page, setPage] = useState(0);
  const [projects, setProjects] = useState<Project[]>();
  const [project, setProject] = useState("");
  const [kind, setKind] = useState("issues");

  useEffect(() => {
    let active = true;
    void command<Report | null>("latest").then(
      (saved) => {
        if (active && saved) setReport((current) => current ?? saved);
      },
      () => undefined,
    );
    return () => {
      active = false;
    };
  }, []);

  function show(value: Report) {
    setReport(value);
    setFormat(undefined);
    setReview(false);
    setQuery("");
    setSeverity("");
    setSubject("");
    setPage(0);
  }
  async function run(op: string, fields: Record<string, unknown>) {
    setBusy(true);
    setError("");
    setNote("");
    try {
      const data = await command<Run | null>(op, fields);
      if (data) {
        show(data.report);
        setTargets(data.targets);
        setTarget(0);
        setConsent(false);
        setHistory(undefined);
        if (!data.historySaved) setNote(c.storage);
      }
    } catch (reason) {
      if (reason === "cancelled") setNote(c.cancelled);
      else setError(c.failed);
    } finally {
      setBusy(false);
    }
  }
  async function loadHistory() {
    setError("");
    try {
      setHistory(await command<Report[]>("history"));
    } catch {
      setError(c.historyError);
    }
  }
  const current = targets[target];
  const counts = (status: Health) =>
    report?.checks.filter((check) => check.status === status).length ?? 0;
  const matches =
    report?.checks.filter(
      (check) =>
        (!severity || severity === check.severity) &&
        (!subject || subject === check.subject) &&
        [advice(locale, check.rule).join(" "), check.subject ?? ""]
          .join(" ")
          .toLocaleLowerCase(locale)
          .includes(query.trim().toLocaleLowerCase(locale)),
    ) ?? [];
  const ordered = [...matches].sort(
    (a, b) =>
      ["high", "medium", "info"].indexOf(a.severity) -
      ["high", "medium", "info"].indexOf(b.severity),
  );
  const prior = history?.find(
    (item) => report && item.at < report.at && item.scope === report.scope,
  );
  const changed = report?.checks.filter((check) =>
    prior?.checks.some(
      (row) =>
        row.id === check.id &&
        row.source === check.source &&
        row.status !== check.status,
    ),
  ).length;
  const content = format && report ? renderReport(report, locale, format) : "";

  async function exportReport(copy: boolean) {
    if (!format || !review) return;
    setError("");
    setNote("");
    try {
      const file = await command<string | null>("export", {
        format,
        content,
        copy,
        consent: review,
      });
      if (copy || file) setNote(c.saved);
    } catch (reason) {
      setError(reason === "passport_file_exists" ? c.exists : c.failed);
    }
  }
  async function savePrivate() {
    if (!review || !project) return;
    setError("");
    setNote("");
    try {
      await passport(project, "saveEntry", {
        entry: {
          ...emptyEntry,
          title: c.report,
          body: content,
          category: kind,
          state: "review",
          source: "AI Doctor",
        },
      });
      setNote(c.saved);
    } catch (reason) {
      setError(passportError(locale, reason));
    }
  }

  return (
    <div className="scheduler-layout">
      <Panel className="scheduler-panel">
        <p>{c.intro}</p>
        {report ? (
          <>
            <div className="scheduler-actions">
              <strong>{statusLabels[locale][overall(report)]}</strong>
              <span>
                {c.checked} ·{" "}
                {report.scope === "all" ? c.every : c[report.scope]} ·{" "}
                {date(locale, report.at)}
              </span>
            </div>
            <dl className="scheduler-tallies">
              {[
                [c.healthy, counts("healthy")],
                [c.warning, counts("warning")],
                [c.error, counts("error")],
                [c.unknown, counts("unknown")],
                [c.skipped, counts("notInstalled") + counts("notChecked")],
              ].map(([label, total]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{total}</dd>
                </div>
              ))}
            </dl>
          </>
        ) : (
          <p>{c.untested}</p>
        )}
        <div className="scheduler-actions">
          {categories.map((category) => (
            <Button
              key={category}
              variant={category === "all" ? "default" : "ghost"}
              disabled={busy}
              onClick={() => void run("run", { category, integrity: false })}
            >
              {category === "all" ? c.run : c[category]}
            </Button>
          ))}
          <Button
            variant="ghost"
            disabled={busy}
            onClick={() => void loadHistory()}
          >
            {c.history}
          </Button>
          {busy && (
            <Button
              variant="ghost"
              onClick={() =>
                void invoke("doctor_cancel").catch(() => setError(c.failed))
              }
            >
              {c.cancel}
            </Button>
          )}
        </div>
        <div aria-live="polite">{busy ? c.busy : note}</div>
        {error && (
          <p className="scheduler-error" role="alert">
            {error}
          </p>
        )}
        <details>
          <summary>{c.details}</summary>
          <div className="scheduler-actions py-2">
            <label className="scheduler-actions">
              {c.config}
              <select
                value={config}
                onChange={(event) => setConfig(event.target.value)}
              >
                <option value="codex">Codex</option>
                <option value="claude">Claude Code</option>
                <option value="vscode">VS Code</option>
              </select>
            </label>
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => void run("config", { format: config })}
            >
              {c.config}
            </Button>
          </div>
          <div className="scheduler-actions py-2">
            <label className="scheduler-actions">
              {c.logType}
              <select
                value={logTool}
                onChange={(event) => setLogTool(event.target.value)}
              >
                <option value="freeLlmApi">FreeLLMAPI</option>
                <option value="codex">Codex</option>
                <option value="claude">Claude Code</option>
                <option value="app">AI Control Center</option>
                <option value="cline">Cline</option>
                <option value="ollama">Ollama</option>
                <option value="other">MCP</option>
              </select>
            </label>
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => void run("log", { tool: logTool })}
            >
              {c.logs}
            </Button>
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() =>
                void run("run", { category: "application", integrity: true })
              }
            >
              {c.integrity}
            </Button>
          </div>
          {current && (
            <div className="flex flex-col items-start gap-3 pt-2">
              <label className="scheduler-actions">
                {c.probe}
                <select
                  value={target}
                  onChange={(event) => {
                    setTarget(Number(event.target.value));
                    setConsent(false);
                  }}
                >
                  {targets.map(({ address, port, path }, index) => (
                    <option key={index} value={index}>
                      {address.includes(":") ? `[${address}]` : address}:{port}
                      {path}
                    </option>
                  ))}
                </select>
              </label>
              <label className="flex items-start gap-2">
                <input
                  type="checkbox"
                  checked={consent}
                  onChange={(event) => setConsent(event.target.checked)}
                />
                <span>{current.path ? c.consentProtocol : c.consentProbe}</span>
              </label>
              <Button
                variant="ghost"
                disabled={busy || !consent}
                onClick={() =>
                  void run("probe", {
                    target: current.address,
                    port: current.port,
                    path: current.path,
                    consent,
                  })
                }
              >
                {current.path ? c.protocol : c.probe}
              </Button>
            </div>
          )}
        </details>
      </Panel>
      {history && (
        <Panel className="scheduler-panel">
          <h2>{c.history}</h2>
          {changed ? (
            <p>
              {c.change} · {changed}
            </p>
          ) : null}
          {history.length ? (
            <div className="scheduler-actions">
              <label className="scheduler-actions">
                {c.history}
                <select
                  value={report?.at ?? ""}
                  onChange={(e) => {
                    const item = history.find(
                      (value) => value.at === Number(e.target.value),
                    );
                    if (item) show(item);
                  }}
                >
                  <option value="">{c.checked}</option>
                  {history.map((item, index) => (
                    <option key={index} value={item.at}>
                      {date(locale, item.at)} ·{" "}
                      {statusLabels[locale][overall(item)]}
                    </option>
                  ))}
                </select>
              </label>
              <Button
                variant="ghost"
                disabled={busy}
                onClick={() => {
                  if (window.confirm(c.confirmClear))
                    void command("clear", { consent: true }).then(
                      () => {
                        setHistory([]);
                        setReport(undefined);
                        setFormat(undefined);
                      },
                      () => setError(c.historyError),
                    );
                }}
              >
                {c.clear}
              </Button>
            </div>
          ) : (
            <p>{c.emptyHistory}</p>
          )}
        </Panel>
      )}
      {report && (
        <Panel className="scheduler-panel">
          <div className="scheduler-actions">
            <label>
              {c.search}{" "}
              <input
                value={query}
                onChange={(event) => {
                  setQuery(event.target.value);
                  setPage(0);
                }}
              />
            </label>
            <label>
              {c.severity}{" "}
              <select
                value={severity}
                onChange={(event) => {
                  setSeverity(event.target.value);
                  setPage(0);
                }}
              >
                <option value="">{c.every}</option>
                <option value="high">{c.high}</option>
                <option value="medium">{c.medium}</option>
                <option value="info">{c.info}</option>
              </select>
            </label>
            <label>
              {c.logType}{" "}
              <select
                value={subject}
                onChange={(event) => {
                  setSubject(event.target.value);
                  setPage(0);
                }}
              >
                <option value="">{c.every}</option>
                {[
                  ...new Set(
                    report.checks.flatMap((check) =>
                      check.subject ? [check.subject] : [],
                    ),
                  ),
                ].map((name) => (
                  <option key={name}>{name}</option>
                ))}
              </select>
            </label>
            <Button
              variant="ghost"
              onClick={() => {
                setFormat("markdown");
                setReview(false);
              }}
            >
              {c.export}
            </Button>
          </div>
          {!ordered.length && <p>{c.noMatches}</p>}
          {ordered.slice(page * 12, page * 12 + 12).map((check) => (
            <Finding key={check.id} check={check} locale={locale} />
          ))}
          {ordered.length > 12 && (
            <div className="scheduler-actions">
              <Button
                variant="ghost"
                aria-label={
                  locale === "ru" ? "Предыдущая страница" : "Previous page"
                }
                disabled={page === 0}
                onClick={() => setPage(page - 1)}
              >
                ←
              </Button>
              <span>
                {page + 1} / {Math.ceil(ordered.length / 12)}
              </span>
              <Button
                variant="ghost"
                aria-label={
                  locale === "ru" ? "Следующая страница" : "Next page"
                }
                disabled={(page + 1) * 12 >= ordered.length}
                onClick={() => setPage(page + 1)}
              >
                →
              </Button>
            </div>
          )}
        </Panel>
      )}
      {format && (
        <Panel className="scheduler-panel">
          <h2>{c.report}</h2>
          <div className="scheduler-actions">
            {(["markdown", "json"] as const).map((value) => (
              <Button
                key={value}
                aria-pressed={value === format}
                variant={value === format ? "default" : "ghost"}
                onClick={() => {
                  setFormat(value);
                  setReview(false);
                }}
              >
                {value === "json" ? "JSON" : "Markdown"}
              </Button>
            ))}
          </div>
          <textarea
            className="min-h-48 w-full"
            aria-label={c.report}
            readOnly
            value={content}
          />
          <label className="scheduler-actions">
            <input
              type="checkbox"
              checked={review}
              onChange={(event) => setReview(event.target.checked)}
            />
            {c.review}
          </label>
          <div className="scheduler-actions">
            <Button disabled={!review} onClick={() => void exportReport(true)}>
              {c.copy}
            </Button>
            <Button
              variant="ghost"
              disabled={!review}
              onClick={() => void exportReport(false)}
            >
              {c.file}
            </Button>
          </div>
          <details>
            <summary>{c.private}</summary>
            <p>{c.privateHint}</p>
            <div className="scheduler-actions">
              {!projects && (
                <Button
                  variant="ghost"
                  onClick={() =>
                    void invoke<Project[]>("time_machine", {
                      action: { op: "projects" },
                    }).then(setProjects, () => setError(c.failed))
                  }
                >
                  {c.project}
                </Button>
              )}
              {projects && (
                <select
                  aria-label={c.project}
                  value={project}
                  onChange={(e) => setProject(e.target.value)}
                >
                  <option value="">{c.project}</option>
                  {projects.map(({ id, name }) => (
                    <option key={id} value={id}>
                      {name}
                    </option>
                  ))}
                </select>
              )}
              <select
                aria-label={c.private}
                value={kind}
                onChange={(event) => setKind(event.target.value)}
              >
                <option value="issues">{c.known}</option>
                <option value="solutions">{c.solutions}</option>
              </select>
              <Button
                variant="ghost"
                disabled={!review || !project}
                onClick={() => void savePrivate()}
              >
                {c.private}
              </Button>
            </div>
          </details>
          <div aria-live="polite">{note}</div>
          {error && (
            <p role="alert" className="scheduler-error">
              {error}
            </p>
          )}
        </Panel>
      )}
    </div>
  );
}

function Finding({ check, locale }: { check: Check; locale: Locale }) {
  const c = labels[locale];
  const [title, action] = advice(locale, check.rule);
  const cause = possibleCause(locale, check.rule);
  const linked = links[check.rule];
  const rows = [
    [
      c.source,
      sources[locale][check.source as keyof typeof sources.en] ?? check.source,
    ],
    [c.duration, ms(locale, check.elapsedMs)],
    [c.severity, c[check.severity]],
    [c.version, check.version],
    [c.model, check.model],
    [c.rule, check.rule],
    [c.repeats, check.repeats > 1 ? check.repeats : undefined],
    [c.runId, check.run],
    [c.first, check.firstAt ? date(locale, check.firstAt) : undefined],
    [c.last, check.lastAt ? date(locale, check.lastAt) : undefined],
    ...evidence(locale, check),
  ];
  return (
    <article className="min-w-0 border-t border-border py-3">
      <div className="scheduler-actions">
        <h3>{check.subject ? `${check.subject} · ${title}` : title}</h3>
        <strong
          className={
            check.status === "error"
              ? "text-danger"
              : check.status === "warning"
                ? "text-warning"
                : "scheduler-meta"
          }
        >
          {statusLabels[locale][check.status]}
        </strong>
      </div>
      <p>{action}</p>
      {cause && (
        <p>
          <strong>{c.cause}</strong> · {cause}
        </p>
      )}
      {(check.status === "warning" || check.status === "error") && (
        <p className="scheduler-meta">{c.verify}</p>
      )}
      {linked && (
        <a className="underline" href={sectionHref(linked)}>
          {c.open}
        </a>
      )}
      <details>
        <summary>{c.details}</summary>
        <dl className="scheduler-tallies">
          {rows
            .filter(([, value]) => value != null)
            .map(([label, value]) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>{value}</dd>
              </div>
            ))}
        </dl>
      </details>
    </article>
  );
}
