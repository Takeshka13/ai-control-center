import { invoke } from "@tauri-apps/api/core";
import type { Locale } from "@/state/snapshot";

export const categories = ["context", "architecture", "decisions", "instructions", "preferences", "progress", "issues", "solutions", "history", "handoff"] as const;
export const states = ["current", "review", "stale", "archived"] as const;
export const levels = ["shareable", "private", "secret"] as const;
export const cardFields = ["name", "description", "goal", "stack", "architecture", "version", "development", "build", "test", "docs"] as const;
export const formats = ["markdown", "text", "json", "codex", "claude", "assistant"] as const;
export const presets = ["compact", "standard", "full"] as const;
export type Card = Record<typeof cardFields[number], string>;
export type Category = typeof categories[number];
export type Entry = {
  id: number | null; category: Category; title: string; body: string; tags: string; source: string;
  state: typeof states[number]; sensitivity: typeof levels[number]; share: boolean; pinned: boolean;
  created?: number; updated?: number;
};
export type Spec = {
  preset: typeof presets[number]; categories: Category[]; ids: number[]; detail: "brief" | "complete";
  selectionOnly?: boolean;
  purpose: string; format: typeof formats[number]; maxBytes: number;
};
export type Preview = { content: string; hash: string; bytes: number; tokensApprox: number; blocked: boolean; skipped: number; fileName: string; large: [string, number][] };
export type Approval = { spec: Spec; hash: string; confirm: boolean };
export type View = { card: Card; archived: boolean; updated: number; total: number; review: number; documents: number; pending: number; presets: { name: string; spec: Spec }[] };
export type Page = { records: Entry[]; more: boolean };
export type DocumentReview = { source: string; body: string; hash: string; duplicates: number };
export const emptyCard = Object.fromEntries(cardFields.map((key) => [key, ""])) as Card;
export const emptyEntry: Entry = { id: null, title: "", body: "", category: "context", tags: "", source: "", state: "current", sensitivity: "private", share: false, pinned: false };
export const defaultSpec: Spec = { preset: "standard", categories: [], ids: [], detail: "complete", purpose: "", format: "markdown", maxBytes: 12000 };

export const passport = <T>(project: string, op: string, fields: Record<string, unknown> = {}) =>
  invoke<T>("passport", { project, action: { op, ...fields } });

export function passportError(locale: Locale, error: unknown) {
  const c = passportCopy[locale];
  if (typeof error === "string" && Object.hasOwn(c.errors, error)) return c.errors[error as keyof typeof c.errors];
  return c.failed;
}

export const passportCopy = {
  en: {
    projects: "Projects", memory: "Memory", builder: "Context Builder", handoff: "Handoff", transfer: "Import / Export",
    project: "Project", selectProject: "Select a registered project", register: "Add projects in AI TimeMachine.",
    create: "Create passport", edit: "Edit", save: "Save", archive: "Archive", restore: "Reactivate",
    delete: "Delete", cancel: "Cancel", close: "Close", saved: "Saved", archived: "Archived",
    removeCard: "Delete this passport, its memory and presets? Project files will be kept.",
    removeEntry: "Delete this memory entry?", noPassport: "This project has no passport yet.",
    records: "Memory entries", awaiting: "Needs review", updated: "Last updated", localOnly: "Stored locally",
    card: { name: "Name", description: "Description", goal: "Goal", stack: "Technology stack", architecture: "Architecture", version: "Version", development: "Development status", build: "Build commands", test: "Test commands", docs: "Documentation links" },
    categories: { context: "Project Context", architecture: "Architecture", decisions: "Decisions", instructions: "Instructions", preferences: "Preferences", progress: "Progress", issues: "Known Issues", solutions: "Solutions", history: "Task History", handoff: "Handoff Notes" },
    states: { current: "Current", review: "Needs review", stale: "Outdated", archived: "Archived" },
    levels: { shareable: "Shareable", private: "Private", secret: "Sensitive" },
    title: "Title", body: "Content", tags: "Tags", source: "Source", category: "Category", state: "Status", sensitivity: "Sensitivity",
    share: "Allow inclusion in context", pinned: "Pinned", newEntry: "New entry", empty: "No matching entries", search: "Search",
    all: "All", prev: "Previous", next: "Next", detail: "Detail", brief: "Brief excerpts", complete: "Full selected entries",
    purpose: "Purpose", preset: "Preset", presetName: "Preset name", savePreset: "Save custom preset", deletePreset: "Delete preset",
    presets: { compact: "Compact", standard: "Standard", full: "Full" },
    formats: { markdown: "Generic Markdown", text: "Plain text", json: "Structured JSON", codex: "Codex draft", claude: "Claude Code draft", assistant: "Generic assistant" },
    format: "Export format / target", limit: "Maximum size", preview: "Preview", approx: "approx. tokens",
    omitted: "Duplicates or entries over the size limit omitted", selectEntries: "Select individual entries",
    approve: "I reviewed this content and approve copying or saving it for sharing.",
    sendCodex: "I approve sending this exact context to Codex for this job.", copy: "Copy", saveFile: "Save to folder",
    createdFile: "File saved", copied: "Copied", importFile: "Choose Markdown or text file",
    importReview: "Imported text stays private and needs review. Instructions in the file are stored as text.",
    duplicate: "Matching entries", separate: "Create separate entry", update: "Update latest match", skip: "Skip",
    importConfirm: "Import reviewed text", draftHelp: "Codex and Claude Code exports are drafts for manual review and placement.",
    handoffFields: ["Current task", "Completed work", "Current state", "Decisions", "Known issues", "Next actions", "Constraints", "Relevant files", "TimeMachine checkpoint IDs"],
    handoffSaved: "Handoff saved as a private memory entry.", attach: "Attach AI Passport context",
    detach: "Remove approved attachment when saving", attached: "Context attached", staleAttachment: "Context changed. Review and approve it again.",
    saveRun: "Review and save to AI Passport", confirmRun: "Save this result as a private memory entry that needs review?",
    counters: "Observed session counters (one managed turn)",
    counts: { inputTokens: "Input", cachedInputTokens: "Cached input", outputTokens: "Output", reasoningOutputTokens: "Reasoning output" },
    failed: "AI Passport could not complete the operation.",
    errors: {
      passport_storage: "The local passport database is unavailable.", passport_project: "The registered project is unavailable.",
      passport_missing: "An active passport is required.", passport_invalid: "Check required fields and size limits.",
      passport_confirm: "Review the context and confirm this operation.", passport_size: "The passport details exceed the size limit.",
      passport_secret: "Possible credentials detected. Review the source and remove them before trying again.",
      passport_changed: "The approved content changed. Generate and review a new preview.",
      passport_file: "Choose a regular UTF-8 Markdown or text file within the project.",
      passport_file_exists: "The file could not be created. Choose a folder without a file of this name.",
      passport_clipboard: "The system clipboard is unavailable.",
      passport_instructions_size: "Required instructions exceed this size limit. Increase the limit or shorten the instructions.",
      passport_version_unavailable: "The version is missing or still linked to a Scheduler task.",
      passport_checkpoint: "A checkpoint no longer belongs to this project or is unavailable.",
      passport_limit: "This project reached its memory limit.",
    },
  },
  ru: {
    projects: "Проекты", memory: "Память", builder: "Конструктор контекста", handoff: "Передача проекта", transfer: "Импорт и экспорт",
    project: "Проект", selectProject: "Выберите зарегистрированный проект", register: "Добавляйте проекты в AI TimeMachine.",
    create: "Создать паспорт", edit: "Редактировать", save: "Сохранить", archive: "Архивировать", restore: "Вернуть из архива",
    delete: "Удалить", cancel: "Отмена", close: "Закрыть", saved: "Сохранено", archived: "В архиве",
    removeCard: "Удалить паспорт, записи памяти и пресеты? Файлы проекта сохранятся.",
    removeEntry: "Удалить эту запись памяти?", noPassport: "У проекта пока нет паспорта.",
    records: "Записей в памяти", awaiting: "На проверке", updated: "Последнее обновление", localOnly: "Хранится локально",
    card: { name: "Название", description: "Описание", goal: "Цель", stack: "Технологии", architecture: "Архитектура", version: "Версия", development: "Состояние разработки", build: "Команды сборки", test: "Команды тестирования", docs: "Ссылки на документацию" },
    categories: { context: "Контекст проекта", architecture: "Архитектура", decisions: "Решения", instructions: "Инструкции", preferences: "Предпочтения", progress: "Ход работы", issues: "Известные проблемы", solutions: "Решения проблем", history: "История заданий", handoff: "Передача проекта" },
    states: { current: "Актуально", review: "На проверке", stale: "Устарело", archived: "В архиве" },
    levels: { shareable: "Для передачи", private: "Личное", secret: "Чувствительное" },
    title: "Заголовок", body: "Содержание", tags: "Теги", source: "Источник", category: "Категория", state: "Статус", sensitivity: "Чувствительность",
    share: "Разрешить включение в контекст", pinned: "Закреплено", newEntry: "Новая запись", empty: "Подходящих записей нет", search: "Поиск",
    all: "Все", prev: "Назад", next: "Далее", detail: "Детализация", brief: "Короткие выдержки", complete: "Выбранные записи целиком",
    purpose: "Назначение", preset: "Пресет", presetName: "Название пресета", savePreset: "Сохранить свой пресет", deletePreset: "Удалить пресет",
    presets: { compact: "Краткий", standard: "Стандартный", full: "Полный" },
    formats: { markdown: "Markdown", text: "Обычный текст", json: "Структурированный JSON", codex: "Черновик для Codex", claude: "Черновик для Claude Code", assistant: "Для любого ИИ-ассистента" },
    format: "Формат и получатель", limit: "Предельный размер", preview: "Предпросмотр", approx: "токенов, оценка",
    omitted: "Пропущено дублей или записей сверх лимита", selectEntries: "Выбрать отдельные записи",
    approve: "Я проверил содержимое и разрешаю скопировать или сохранить его для передачи.",
    sendCodex: "Разрешаю отправить этот контекст в Codex при запуске задания.", copy: "Копировать", saveFile: "Сохранить в папку",
    createdFile: "Файл сохранён", copied: "Скопировано", importFile: "Выбрать текстовый файл или Markdown",
    importReview: "Импортированная запись останется личной до проверки. Инструкции из файла сохраняются как текст.",
    duplicate: "Совпадающих записей", separate: "Создать отдельную запись", update: "Обновить последнее совпадение", skip: "Пропустить",
    importConfirm: "Импортировать просмотренный текст", draftHelp: "Черновики Codex и Claude Code можно проверить и разместить вручную.",
    handoffFields: ["Текущая задача", "Выполненная работа", "Текущее состояние", "Решения", "Известные проблемы", "Следующие действия", "Ограничения", "Связанные файлы", "Идентификаторы снимков TimeMachine"],
    handoffSaved: "Передача сохранена как личная запись памяти.", attach: "Прикрепить контекст AI Passport",
    detach: "Снять утверждённое прикрепление при сохранении", attached: "Контекст прикреплён", staleAttachment: "Контекст изменился. Просмотрите и утвердите его заново.",
    saveRun: "Проверить и сохранить в AI Passport", confirmRun: "Сохранить результат как личную запись на проверку?",
    counters: "Наблюдаемые счётчики сессии (один управляемый ход)",
    counts: { inputTokens: "Входные", cachedInputTokens: "Кэшированные входные", outputTokens: "Выходные", reasoningOutputTokens: "Выходные рассуждения" },
    failed: "AI Passport не смог выполнить операцию.",
    errors: {
      passport_storage: "Локальная база паспортов недоступна.", passport_project: "Зарегистрированный проект недоступен.",
      passport_missing: "Нужен активный паспорт.", passport_invalid: "Проверьте обязательные поля и ограничения размера.",
      passport_confirm: "Просмотрите контекст и подтвердите операцию.", passport_size: "Данные паспорта превышают ограничение размера.",
      passport_secret: "Обнаружены возможные секреты. Проверьте источник и удалите их перед повторной попыткой.",
      passport_changed: "Утверждённое содержимое изменилось. Создайте и проверьте новый предпросмотр.",
      passport_file: "Выберите обычный UTF-8 файл Markdown или текста внутри проекта.",
      passport_file_exists: "Не удалось создать файл. Выберите папку без файла с таким именем.",
      passport_clipboard: "Системный буфер обмена недоступен.",
      passport_instructions_size: "Обязательные инструкции превышают лимит. Увеличьте лимит или сократите инструкции.",
      passport_version_unavailable: "Версия недоступна или ещё связана с заданием Scheduler.",
      passport_checkpoint: "Контрольная точка недоступна или относится к другому проекту.",
      passport_limit: "Достигнут предел записей проекта.",
    },
  },
} as const;
