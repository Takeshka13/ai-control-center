import { formatBytes } from "@/lib/bytes";
import type { Locale } from "@/state/snapshot";

type Advice = readonly [title: string, action: string];
type Pair = readonly [Advice, Advice];

export const rules = {
  tool: [
    [
      "Tool detected or checked",
      "Open AI Task Manager for installation, processes and observed session activity.",
    ],
    [
      "Проверка ИИ-инструмента",
      "Откройте AI Task Manager, чтобы проверить установку, процессы и активность сессий.",
    ],
  ],
  missingExecutable: [
    [
      "MCP executable is missing",
      "Check the configured file path against the tool's installation. Correct it in the tool, then run the check again.",
    ],
    [
      "Исполняемый файл MCP не найден",
      "Сверьте путь в конфигурации с местом установки. Исправьте его в инструменте и повторите проверку.",
    ],
  ],
  pathLookup: [
    [
      "Command not found on the app's PATH",
      "Check the tool's installation and the environment of the app that launches MCP. Its PATH may differ from Doctor's.",
    ],
    [
      "Команда не найдена в PATH приложения",
      "Проверьте установку и окружение программы, запускающей MCP. Её PATH может отличаться от PATH Doctor.",
    ],
  ],
  configMissing: [
    [
      "Configuration file not found",
      "Select the MCP file for the active workspace or profile if you use one.",
    ],
    [
      "Файл конфигурации не найден",
      "Выберите MCP-файл активного проекта или профиля, если он используется.",
    ],
  ],
  invalidConfig: [
    [
      "MCP configuration could not be validated",
      "Check the file syntax and the command or URL required by the chosen transport. Select the config again to verify.",
    ],
    [
      "Конфигурация MCP не прошла проверку",
      "Проверьте синтаксис файла и команду или URL для выбранного транспорта. Затем выберите файл ещё раз.",
    ],
  ],
  transport: [
    [
      "Transport could not be verified",
      "Compare the transport with the client documentation for your version.",
    ],
    [
      "Транспорт не удалось проверить",
      "Сверьте тип транспорта с документацией для вашей версии клиента.",
    ],
  ],
  workingDirectory: [
    [
      "Working directory is unavailable",
      "Check that the configured working directory exists and is accessible to the MCP client.",
    ],
    [
      "Рабочий каталог недоступен",
      "Проверьте, что каталог существует и доступен клиенту MCP.",
    ],
  ],
  mcpPassive: [
    [
      "MCP runtime not checked",
      "Review the configuration in your client. For a discovered loopback endpoint you can separately check whether it accepts TCP connections.",
    ],
    [
      "Работа MCP не проверялась",
      "Проверьте конфигурацию в клиенте. Для найденного локального адреса можно отдельно проверить доступность TCP.",
    ],
  ],
  socketAvailable: [
    [
      "Local TCP connection accepted",
      "Check initialization and tool availability inside the MCP client. An open socket only confirms transport reachability.",
    ],
    [
      "Локальное TCP-соединение принято",
      "Проверьте инициализацию и доступность инструментов в клиенте MCP. Открытый порт подтверждает только доступность транспорта.",
    ],
  ],
  socketError: [
    [
      "Local TCP connection failed",
      "Check whether the expected MCP service is listening on this address and port, then retry.",
    ],
    [
      "Локальное TCP-соединение не установлено",
      "Проверьте, слушает ли нужный сервис MCP этот адрес и порт, затем повторите проверку.",
    ],
  ],
  mcpTimeout: [
    [
      "MCP connection timed out",
      "Check whether the service is running and replying. Compare the configured address and the time of the failure.",
    ],
    [
      "Истекло время ожидания MCP",
      "Проверьте, запущен ли сервис и отвечает ли он. Сверьте адрес и время сбоя.",
    ],
  ],
  mcpConfiguration: [
    [
      "Local endpoint passed configuration checks",
      "The endpoint is eligible for read-only discovery.",
    ],
    [
      "Локальная конфигурация прошла проверку",
      "Для этого адреса доступно чтение протокольных метаданных.",
    ],
  ],
  mcpHttpTransport: [
    [
      "HTTP transport",
      "An HTTP response confirms the connection. Review the protocol result separately.",
    ],
    [
      "Транспорт HTTP",
      "Ответ HTTP подтверждает соединение. Результат проверки протокола указан отдельно.",
    ],
  ],
  freeLlmLocal: [
    [
      "FreeLLMAPI local protocol check",
      "Check the configured local endpoint from the MCP section. A local reply only describes the connection to the MCP server.",
    ],
    [
      "Локальная проверка FreeLLMAPI",
      "Проверьте настроенный локальный адрес в разделе MCP. Локальный ответ подтверждает только подключение к серверу MCP.",
    ],
  ],
  freeLlmGateway: [
    [
      "Local FreeLLMAPI reached, upstream HTTP 502 observed",
      "Check AUTO route availability around the error time. Rerun local discovery to verify the MCP connection separately.",
    ],
    [
      "Локальный FreeLLMAPI ответил, во внешнем запросе наблюдался HTTP 502",
      "Проверьте доступность маршрутов AUTO на момент ошибки. Повторите локальную проверку MCP отдельно.",
    ],
  ],
  mcpProtocol: [
    [
      "MCP protocol version",
      "Compare the confirmed version with the MCP client used by the tool.",
    ],
    [
      "Версия протокола MCP",
      "Сверьте подтверждённую версию с клиентом MCP, который использует инструмент.",
    ],
  ],
  mcpCapabilities: [
    [
      "Server capabilities",
      "The server advertises these capabilities in its protocol response.",
    ],
    ["Возможности сервера", "Сведения получены из ответа сервера MCP."],
  ],
  mcpToolList: [
    [
      "Tool catalog",
      "The count covers the first page. To verify a specific tool, use your client separately.",
    ],
    [
      "Каталог инструментов",
      "Число относится к первой странице. Отдельный инструмент можно проверить в вашем клиенте.",
    ],
  ],
  mcpToolRun: [
    [
      "Tool execution was not tested",
      "This check reads metadata and doesn't run tools or send inference requests.",
    ],
    [
      "Выполнение инструментов не проверялось",
      "Проверка читает метаданные и не запускает инструменты или запросы к моделям.",
    ],
  ],
  mcpResponse: [
    [
      "MCP response could not be verified",
      "Check the configured endpoint and its Streamable HTTP support. Inspect the server log for malformed or oversized responses.",
    ],
    [
      "Не удалось подтвердить ответ MCP",
      "Проверьте адрес и поддержку Streamable HTTP. Посмотрите журнал сервера на предмет повреждённых или слишком больших ответов.",
    ],
  ],
  mcpVersion: [
    [
      "No supported MCP version confirmed",
      "Check the server's published version and compare it with Doctor's supported revisions.",
    ],
    [
      "Совместимая версия MCP не подтверждена",
      "Посмотрите версию сервера в документации и сравните с поддерживаемыми версиями Doctor.",
    ],
  ],
  mcpRedirect: [
    [
      "Server requested a redirect",
      "Use the final, confirmed loopback endpoint directly.",
    ],
    [
      "Сервер запросил перенаправление",
      "Укажите конечный подтверждённый локальный адрес напрямую.",
    ],
  ],
  mcpAuthorization: [
    [
      "Server requires credentials or denied the request",
      "Check authorization in your MCP client. Doctor sends no saved credentials.",
    ],
    [
      "Сервер требует авторизации или отклонил запрос",
      "Проверьте доступ в вашем MCP-клиенте. Doctor не передаёт сохранённые учётные данные.",
    ],
  ],
  mcpUpstream: [
    [
      "The endpoint returned an HTTP error",
      "Use the status and local server logs to identify which layer returned the error.",
    ],
    [
      "Конечная точка вернула ошибку HTTP",
      "Используйте код и журнал локального сервера, чтобы выяснить, на каком уровне произошёл сбой.",
    ],
  ],
  handshake: [
    [
      "MCP initialization failed",
      "Compare client and server versions and transport. Check the client log for a confirmed protocol error.",
    ],
    [
      "Инициализация MCP завершилась ошибкой",
      "Сверьте версии клиента и сервера, а также транспорт. Проверьте журнал клиента на подтверждённую ошибку протокола.",
    ],
  ],
  closed: [
    [
      "MCP connection closed",
      "Check whether the server stopped or restarted around the time of the event.",
    ],
    [
      "Соединение MCP закрылось",
      "Проверьте, останавливался или перезапускался ли сервер во время события.",
    ],
  ],
  http400: [
    [
      "Provider rejected the request",
      "Review supported parameters and AUTO routing. A malformed or incompatible request is possible.",
    ],
    [
      "Провайдер отклонил запрос",
      "Проверьте поддерживаемые параметры и AUTO. Запрос мог содержать несовместимые параметры.",
    ],
  ],
  http401: [
    [
      "Provider could not authenticate the request",
      "Check the credential configuration in the provider or MCP client without sharing credentials.",
    ],
    [
      "Провайдер не подтвердил авторизацию",
      "Проверьте настройку учётных данных в провайдере или клиенте MCP. Не публикуйте их.",
    ],
  ],
  http403: [
    [
      "Provider denied access",
      "Check account permissions and model availability under the provider's policy.",
    ],
    [
      "Провайдер отказал в доступе",
      "Проверьте разрешения аккаунта и доступность модели согласно правилам провайдера.",
    ],
  ],
  http429: [
    [
      "Provider limited this request",
      "Follow Retry-After when available and check the affected route. HTTP 429 alone does not establish an account-wide quota limit.",
    ],
    [
      "Провайдер ограничил этот запрос",
      "Учитывайте Retry-After и проверьте затронутый маршрут. Один HTTP 429 не доказывает исчерпание всей квоты.",
    ],
  ],
  http500: [
    [
      "Provider reported an internal error",
      "Check the provider's status. Retry only after it recovers.",
    ],
    [
      "Провайдер сообщил о внутренней ошибке",
      "Проверьте состояние провайдера и повторите запрос после восстановления.",
    ],
  ],
  http502: [
    [
      "Gateway returned HTTP 502",
      "Check the provider and AUTO route status around the recorded error time.",
    ],
    [
      "Шлюз вернул HTTP 502",
      "Проверьте состояние провайдера и маршрута AUTO на момент ошибки.",
    ],
  ],
  http503: [
    [
      "Provider temporarily unavailable",
      "Check service status and respect Retry-After if supplied.",
    ],
    [
      "Провайдер временно недоступен",
      "Проверьте состояние сервиса и учитывайте Retry-After, если он указан.",
    ],
  ],
  http504: [
    [
      "Gateway timed out",
      "Check upstream service availability and compare the time with other failures.",
    ],
    [
      "Шлюз не дождался ответа",
      "Проверьте доступность внешнего сервиса и сопоставьте время с другими сбоями.",
    ],
  ],
  routing: [
    [
      "FreeLLMAPI routing evidence is limited",
      "Review observed MCP calls and service statistics in AI Task Manager. No model request was sent by Doctor.",
    ],
    [
      "Данные о маршрутизации FreeLLMAPI ограничены",
      "Посмотрите наблюдавшиеся MCP-вызовы и статистику в AI Task Manager. Doctor не отправлял запрос модели.",
    ],
  ],
  modelMismatch: [
    [
      "Selected model may not fit the task",
      "Check the model's declared capabilities and supported capability filters for AUTO.",
    ],
    [
      "Выбранная модель может не подходить для задачи",
      "Проверьте заявленные возможности модели и доступные фильтры маршрута AUTO.",
    ],
  ],
  quotaExhausted: [
    [
      "Observed Codex quota is exhausted",
      "Open Scheduler to inspect the quota window. Wait for fresh confirmation of availability before retrying.",
    ],
    [
      "Наблюдаемая квота Codex исчерпана",
      "Посмотрите окно квоты в Scheduler. Дождитесь свежего подтверждения доступности перед повторным запуском.",
    ],
  ],
  quotaUnknown: [
    [
      "Codex quota is unconfirmed",
      "Scheduler waits if fresh quota data is absent. Check the latest observation in AI Task Manager and review the job in Scheduler.",
    ],
    [
      "Доступность квоты Codex не подтверждена",
      "Без свежих данных Scheduler ждёт. Проверьте последнее наблюдение в AI Task Manager и откройте задание в Scheduler.",
    ],
  ],
  quotaAvailable: [
    [
      "Codex quota was recently observed",
      "Open Scheduler for the observed windows and reset times. Availability can change.",
    ],
    [
      "Получены свежие данные о квоте Codex",
      "Окна квоты и время сброса доступны в Scheduler. Доступность может измениться.",
    ],
  ],
  telemetry: [
    [
      "Dashboard telemetry",
      "If the sample is stale or unavailable, reopen Dashboard and check that readings update.",
    ],
    [
      "Телеметрия Dashboard",
      "Если данные устарели или недоступны, откройте Dashboard и проверьте, обновляются ли показатели.",
    ],
  ],
  gpu: [
    [
      "GPU data coverage",
      "Check the GPU in Dashboard. Some hardware and drivers do not expose every counter.",
    ],
    [
      "Доступность данных GPU",
      "Проверьте GPU в Dashboard. Некоторые устройства и драйверы предоставляют не все показатели.",
    ],
  ],
  scheduler: [
    [
      "Scheduler queue and executor",
      "Open Scheduler to check if the queue is paused and if the managed Codex executor is available.",
    ],
    [
      "Очередь и исполнитель Scheduler",
      "Откройте Scheduler и проверьте, приостановлена ли очередь и доступен ли исполнитель Codex.",
    ],
  ],
  approval: [
    [
      "Scheduler needs your decision",
      "Open the blocked job and review the approval it requests.",
    ],
    [
      "Scheduler ждёт вашего решения",
      "Откройте заблокированное задание и проверьте, какое разрешение требуется.",
    ],
  ],
  checkpoint: [
    [
      "A protective checkpoint failed",
      "Check project access and available storage in TimeMachine. Review the failing run before retrying.",
    ],
    [
      "Не удалось создать защитный снимок",
      "Проверьте доступ к проекту и свободное место в TimeMachine. Просмотрите историю запуска перед повтором.",
    ],
  ],
  interrupted: [
    [
      "Scheduler has interrupted work",
      "Review the last run before explicitly retrying. Its final state was not confirmed.",
    ],
    [
      "Есть прерванные задания Scheduler",
      "Проверьте последний запуск перед ручным повтором. Его итоговое состояние не подтверждено.",
    ],
  ],
  passport: [
    [
      "AI Passport memory and document review",
      "Open the project's Passport to check documents awaiting review. Doctor does not rescan project files.",
    ],
    [
      "Память AI Passport и проверка документов",
      "Откройте паспорт проекта и просмотрите документы, ожидающие проверки. Doctor не пересканирует файлы проекта.",
    ],
  ],
  contextChanged: [
    [
      "AI Passport context needs new approval",
      "Compare the approved and current context in Scheduler. Review the full package before approving it again.",
    ],
    [
      "Контекст AI Passport требует нового согласования",
      "Сравните утверждённый и текущий контекст в Scheduler. Прочитайте пакет целиком перед повторным согласованием.",
    ],
  ],
  timeline: [
    [
      "TimeMachine project access",
      "Open TimeMachine to check unavailable projects and remaining storage. This check does not create or restore files.",
    ],
    [
      "Доступ к проектам TimeMachine",
      "Откройте TimeMachine, чтобы проверить недоступные проекты и свободное место. Эта проверка не создаёт и не восстанавливает файлы.",
    ],
  ],
  connect: [
    [
      "AI Connect server and pairing",
      "Open AI Connect to check that the server is enabled, the chosen interface is available, and the device has paired.",
    ],
    [
      "Сервер и сопряжение AI Connect",
      "Откройте AI Connect и проверьте, включён ли сервер, доступен ли интерфейс и сопряжено ли устройство.",
    ],
  ],
  port: [
    [
      "AI Connect could not bind a busy port",
      "Choose another local port in AI Connect and retry. Keep network protection enabled.",
    ],
    [
      "AI Connect не смог занять локальный порт",
      "Выберите другой локальный порт в AI Connect и повторите запуск. Оставьте сетевую защиту включённой.",
    ],
  ],
  sqlite: [
    [
      "Local SQLite database",
      "If the database cannot be read, check local storage access. Run the separate integrity check before considering any repair.",
    ],
    [
      "Локальная база SQLite",
      "Если база не читается, проверьте доступ к хранилищу. Запустите отдельную проверку целостности перед любым восстановлением.",
    ],
  ],
  webview: [
    [
      "WebView2 runtime",
      "If the app cannot start on another PC, check that the Microsoft Edge WebView2 Runtime is installed there.",
    ],
    [
      "Среда выполнения WebView2",
      "Если приложение не запускается на другом ПК, проверьте наличие Microsoft Edge WebView2 Runtime.",
    ],
  ],
  webviewMissing: [
    [
      "Log reports a missing WebView2 Runtime",
      "On the affected PC, install WebView2 Runtime using Microsoft's installer and retry launch.",
    ],
    [
      "В журнале указано отсутствие WebView2 Runtime",
      "На затронутом ПК установите WebView2 Runtime из официального установщика Microsoft и повторите запуск.",
    ],
  ],
  webview1412: [
    [
      "Windows reported an open window class (1412)",
      "Check whether it occurs at exit and whether the app or its WebView2 processes remain. This message does not establish data loss.",
    ],
    [
      "Windows сообщила об открытых окнах класса (1412)",
      "Проверьте, возникает ли сообщение при выходе и остаются ли процессы приложения или WebView2. Само предупреждение не доказывает потерю данных.",
    ],
  ],
  performance: [
    [
      "Current application resource sample",
      "Compare samples taken under the same conditions. Working sets can share pages, and a single sample cannot establish memory growth.",
    ],
    [
      "Текущий замер ресурсов приложения",
      "Сравнивайте замеры в одинаковых условиях. Рабочие наборы могут содержать общие страницы, а один замер не показывает рост памяти.",
    ],
  ],
  evidence: [
    [
      "No current evidence",
      "Open AI Task Manager to refresh the observations and repeat the check.",
    ],
    [
      "Свежих данных нет",
      "Обновите данные в AI Task Manager и повторите проверку.",
    ],
  ],
  logLimit: [
    [
      "Only the selected log tail was checked",
      "Use the tool and severity filters to find recognized events. Unknown lines and raw text are excluded.",
    ],
    [
      "Проверен только конец выбранного журнала",
      "Воспользуйтесь фильтрами инструмента и важности. Неизвестные строки и исходный текст исключены.",
    ],
  ],
} as const satisfies Record<string, Pair>;

export type Rule = keyof typeof rules;
export const advice = (locale: Locale, rule: Rule): Advice =>
  rules[rule][locale === "ru" ? 1 : 0];

export const statusLabels = {
  en: {
    healthy: "Healthy",
    warning: "Warning",
    error: "Error",
    unknown: "Unknown",
    notInstalled: "Not installed in checked locations",
    notChecked: "Not checked",
  },
  ru: {
    healthy: "Норма",
    warning: "Предупреждение",
    error: "Ошибка",
    unknown: "Неизвестно",
    notInstalled: "Не найдено в проверенных местах",
    notChecked: "Не проверено",
  },
};
export type Health = keyof typeof statusLabels.en;
export type Category =
  "all" | "tools" | "mcp" | "providers" | "application" | "performance";
export type Check = {
  id: string;
  category: Category;
  rule: Rule;
  status: Health;
  severity: "high" | "medium" | "info";
  elapsedMs: number;
  source: string;
  subject: string | null;
  version: string | null;
  model?: string;
  values: Record<string, number>;
  firstAt: number | null;
  lastAt: number | null;
  repeats: number;
  run: number | null;
};
export type Report = {
  at: number;
  durationMs: number;
  checks: Check[];
  scope: Category;
};
export type Format = "markdown" | "json";

const valueLabels: Record<string, [string, string]> = {
  configurationFound: ["Configuration detected", "Конфигурация обнаружена"],
  configurationValid: [
    "Configuration valid for the probe",
    "Конфигурация подходит для проверки",
  ],
  capabilities: ["Recognized capabilities", "Распознанные возможности"],
  toolCount: ["Tools on first page", "Инструменты на первой странице"],
  more: ["Additional pages", "Есть другие страницы"],
  httpCode: ["HTTP status", "Код HTTP"],
  skippedRecords: [
    "Invalid or incomplete records skipped",
    "Пропущено повреждённых или неполных записей",
  ],
  requestErrors: ["Observed failures", "Наблюдавшиеся ошибки"],
  structuredReplies: [
    "Structured replies (utility unverified)",
    "Структурированные ответы (полезность не проверялась)",
  ],
  unclassifiedReplies: ["Unclassified replies", "Неклассифицированные ответы"],
  ageMs: ["Sample age", "Возраст данных"],
  sources: ["Sources", "Источники"],
  workingBytes: ["Working set", "Рабочий набор"],
  privateBytes: ["Private resident RAM", "Частная резидентная RAM"],
  cpuBasisPoints: ["App CPU", "CPU приложения"],
  processCpuPercent: ["CPU (sum across cores)", "CPU (сумма по ядрам)"],
  webviews: ["WebView2 processes", "Процессы WebView2"],
  env: [
    "Environment references (values hidden)",
    "Ссылки на окружение (значения скрыты)",
  ],
  processes: ["Processes", "Процессы"],
  port: ["Port", "Порт"],
  pending: ["Pending", "Ожидает"],
  sessions: ["Sessions", "Сессии"],
  activeSessions: ["Active sessions", "Активные сессии"],
  sessionErrors: ["Session errors", "Ошибки сессий"],
  requests: ["Observed requests", "Наблюдаемые запросы"],
  calls: ["Observed MCP calls", "Наблюдаемые вызовы MCP"],
  autoCalls: [
    "Calls explicitly routed through AUTO",
    "Вызовы с подтверждённым маршрутом AUTO",
  ],
  modelObserved: ["Calls with model metadata", "Вызовы с метаданными модели"],
  inputTokens: ["Input tokens", "Входные токены"],
  outputTokens: ["Output tokens", "Выходные токены"],
  activeExecutors: [
    "Running Scheduler executors",
    "Активные исполнители Scheduler",
  ],
  running: ["Running jobs", "Запущенные задания"],
  waitingForQuota: ["Jobs waiting for quota", "Задания, ожидающие квоту"],
  paused: ["Queue paused", "Очередь приостановлена"],
  executor: ["Managed executor available", "Исполнитель доступен"],
  affected: ["Affected jobs", "Затронутые задания"],
  configuredInterface: ["Interface selected", "Интерфейс выбран"],
  projects: ["Projects", "Проекты"],
  unavailableProjects: ["Unavailable projects", "Недоступные проекты"],
  schemaVersion: ["Schema version", "Версия схемы"],
  recoveries: ["Recorded restore operations", "Записи о восстановлении"],
  integrity: ["SQLite quick check passed", "Быстрая проверка SQLite пройдена"],
  passports: ["Active passports", "Активные паспорта"],
  bytes: ["Read from log", "Прочитано из журнала"],
  freeBytes: [
    "Checkpoint storage free space",
    "Свободное место хранилища снимков",
  ],
  checkpointErrors: [
    "Observed checkpoint errors",
    "Наблюдаемые ошибки снимков",
  ],
  quotaPrimaryPercent: ["Primary quota used", "Использовано основной квоты"],
  quotaSecondaryPercent: [
    "Secondary quota used",
    "Использовано дополнительной квоты",
  ],
  quotaPrimaryReset: [
    "Observed primary reset time",
    "Наблюдаемое время сброса основной квоты",
  ],
  quotaSecondaryReset: [
    "Observed secondary reset time",
    "Наблюдаемое время сброса дополнительной квоты",
  ],
};

export const date = (locale: Locale, at: number) =>
  new Date(at).toLocaleString(locale, {
    dateStyle: "medium",
    timeStyle: "medium",
  });
export const ms = (locale: Locale, value: number) =>
  `${value} ${locale === "ru" ? "мс" : "ms"}`;
export function evidence(locale: Locale, check: Check) {
  const index = locale === "ru" ? 1 : 0;
  return Object.entries(check.values).map(([field, value]) => {
    const formatted = /bytes$/i.test(field)
      ? formatBytes(value, locale)
      : field.endsWith("Ms")
        ? ms(locale, value)
        : field.endsWith("Reset")
          ? date(locale, value)
          : field === "cpuBasisPoints" || field.endsWith("Percent")
            ? new Intl.NumberFormat(locale, {
                style: "percent",
                maximumFractionDigits: 2,
              }).format(value / 10_000)
            : new Intl.NumberFormat(locale).format(value);
    return [valueLabels[field]?.[index] ?? field, formatted] as const;
  });
}

export function possibleCause(locale: Locale, rule: Rule) {
  if (rule !== "http502" && rule !== "freeLlmGateway") return undefined;
  return locale === "ru"
    ? "Возможен сбой внешнего сервиса или маршрутизации AUTO. По имеющимся данным причину установить нельзя."
    : "An upstream service or AUTO routing may have failed. The evidence does not establish which one.";
}

export function renderReport(report: Report, locale: Locale, format: Format) {
  const rows = report.checks.map((check) => {
    const [observation, nextAction] = advice(locale, check.rule);
    return {
      ...check,
      observation,
      nextAction,
      possibleCause: possibleCause(locale, check.rule),
    };
  });
  if (format === "json")
    return JSON.stringify(
      { schemaVersion: 1, ...report, checks: rows },
      null,
      2,
    );
  return [
    "# AI Doctor",
    date(locale, report.at),
    ...rows.flatMap((check) => [
      "",
      `## ${check.observation}${check.subject ? ` · ${check.subject}` : ""}`,
      `- ${statusLabels[locale][check.status]} · ${check.source}${check.version ? ` · v${check.version}` : ""} · ${ms(locale, check.elapsedMs)}`,
      ...evidence(locale, check).map(
        ([label, value]) => `- ${label} — ${value}`,
      ),
      ...(check.lastAt ? [`- ${date(locale, check.lastAt)}`] : []),
      ...(check.possibleCause ? [check.possibleCause] : []),
      check.nextAction,
    ]),
  ].join("\n");
}
