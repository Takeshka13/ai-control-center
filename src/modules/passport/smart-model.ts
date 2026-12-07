import { invoke } from "@tauri-apps/api/core";
import type { Card, Category, Preview, Spec } from "./model";

export type Source = { path: string; category: Category; bytes: number | null; status: "new" | "changed" | "missing" | "blocked" | "unavailable" | "current" | "missingReviewed";
  token: string | null; body: string | null; before: string | null; checked: number | null; imported: number | null };
export type Scan = { documents: Source[]; fields: Partial<Record<keyof Card, { value: string; source: string }>> };
export type Recommendation = { spec: Spec; preview: Preview; selected: { id: number; title: string; reason: "instruction" | "match" | "pinned" | "category" }[];
  private: number; excluded: number };
export type SchedulerDraft = { project: string; goal: string; spec: Spec };
let draft: SchedulerDraft | undefined;
export function prepareScheduler(value: SchedulerDraft) { draft = value; }
export function pendingSchedulerDraft() { return draft; }
export function clearSchedulerDraft() { draft = undefined; }

export const smart = <T>(project: string, op: string, fields: Record<string, unknown> = {}) =>
  invoke<T>("passport_smart", { project, action: { op, ...fields } });

export const smartCopy = {
  en: {
    intro: "Keep project knowledge in one place. Give the next AI session the background it needs to continue your work.",
    folder: "Choose project folder", projectMissing: "Choose a folder to start remembering this project.",
    empty: "This project has no passport. Start with its existing documentation.",
    create: "Create project passport", createHint: "Find documents and fill in the project details.",
    update: "Update project memory", updateHint: "Review new, changed and missing documents.",
    session: "Prepare a new session", sessionHint: "Build a context package for Codex, Claude Code or another assistant.",
    schedule: "Create Scheduler task", scheduleHint: "Bring the project and proposed context to the task editor.",
    handoff: "Prepare a handoff", handoffHint: "Pass along progress, open questions and a checkpoint.",
    advanced: "Advanced memory tools", advancedHint: "Edit records, build custom packages and compare versions.",
    home: "Passport overview", documents: "Linked documents", changes: "Changes to review", memoryState: "Memory status",
    ready: "Ready", privateOnly: "Local until approved for sharing", noNotes: "No memory entries yet", archived: "Archived",
    steps: ["Choose project", "Find documentation", "Review project details", "Confirm documents", "Ready"],
    search: "Find documentation", next: "Continue", back: "Back", cancel: "Return to overview",
    guide: "Select the documents you want to keep. Open a file to see its content and approve sharing separately.",
    discovered: "Documents found", noFiles: "No eligible documentation found. You can still create a passport.",
    selection: "Selected", selectAll: "Select available changes", open: "Review file", source: "Source",
    localSuggestion: "Suggested locally", fromFolder: "Project folder",
    confirmation: "Confirm the selected documents. The files on disk stay as they are.",
    finish: "Create passport and import", apply: "Apply selected updates", done: "Your passport is ready",
    updated: "Memory updated", noChanges: "No document changes to import.", pending: "Awaiting review",
    status: { new: "New", changed: "Changed", missing: "Missing", blocked: "Sensitive content", unavailable: "Unavailable", current: "Current", missingReviewed: "Missing · memory kept" },
    keep: "Keep previous memory", keepHint: "Saved memory stays available when a file is missing.",
    previous: "Saved text", current: "File on disk", checked: "Checked", imported: "Imported",
    shareDoc: "I reviewed this document and allow it in shareable packages", remainsPrivate: "Private until you allow sharing",
    target: "AI tool", goal: "Session goal", purpose: "What do you want to accomplish?", suggest: "Suggest context",
    kinds: { continue: "Continue development", fix: "Fix an issue", architecture: "Understand the architecture", review: "Review changes", docs: "Write documentation" },
    selected: "Included records", excluded: "Excluded records", privateCount: "Private or unapproved", otherCount: "Outside the selection or size limit",
    reason: { instruction: "Approved project instruction", match: "Matches the goal", pinned: "Pinned in memory", category: "Relevant category" },
    noSelected: "The package contains project details. Review memory sharing permissions to include more.",
    copy: "Copy context", saveFile: "Save context file", copied: "Context copied", saved: "Context file saved",
    draft: "Open Scheduler editor", draftHint: "The editor will ask for separate permission to send the context.",
    runSource: "Use latest completed Scheduler result", memorySource: "Use a memory entry", noRun: "No completed Scheduler result is available.",
    runReview: "Review and edit result", confirmNote: "Save as private memory",
  },
  ru: {
    intro: "Соберите знания о проекте в одном месте, чтобы новая ИИ-сессия могла продолжить работу с нужным контекстом.",
    folder: "Выбрать папку проекта", projectMissing: "Выберите папку, чтобы начать собирать память проекта.",
    empty: "У проекта пока нет паспорта. Начните с его документации.",
    create: "Создать паспорт проекта", createHint: "Найти документы и заполнить сведения о проекте.",
    update: "Обновить память проекта", updateHint: "Проверить новые, изменённые и отсутствующие документы.",
    session: "Подготовить новую сессию", sessionHint: "Собрать контекст для Codex, Claude Code или другого ассистента.",
    schedule: "Создать задание Scheduler", scheduleHint: "Передать проект и предложенный контекст в редактор задания.",
    handoff: "Подготовить передачу работы", handoffHint: "Передать прогресс, открытые вопросы и контрольную точку.",
    advanced: "Расширенное управление памятью", advancedHint: "Редактировать записи, собирать пакеты и сравнивать версии.",
    home: "Обзор паспорта", documents: "Связанных документов", changes: "Изменений на проверке", memoryState: "Состояние памяти",
    ready: "Готова", privateOnly: "Передача только после согласия", noNotes: "Записей пока нет", archived: "В архиве",
    steps: ["Выбор проекта", "Поиск документации", "Проверка сведений о проекте", "Подтверждение документов", "Готово"],
    search: "Найти документацию", next: "Продолжить", back: "Назад", cancel: "Вернуться к обзору",
    guide: "Выберите документы, которые хотите сохранить. Откройте файл, чтобы увидеть его содержимое и отдельно разрешить передачу.",
    discovered: "Найденные документы", noFiles: "Подходящих документов нет. Паспорт можно заполнить вручную.",
    selection: "Выбрано", selectAll: "Выбрать доступные изменения", open: "Просмотреть файл", source: "Источник",
    localSuggestion: "Найдено локально", fromFolder: "Папка проекта",
    confirmation: "Подтвердите выбранные документы. Исходные файлы останутся без изменений.",
    finish: "Создать паспорт и импортировать", apply: "Применить выбранные обновления", done: "Паспорт готов",
    updated: "Память обновлена", noChanges: "Изменений для импорта нет.", pending: "На проверке",
    status: { new: "Новый", changed: "Изменён", missing: "Отсутствует", blocked: "Чувствительное содержимое", unavailable: "Недоступен", current: "Актуален", missingReviewed: "Отсутствует · память сохранена" },
    keep: "Оставить сохранённую память", keepHint: "Сохранённая память остаётся доступной, даже если исходный файл исчез.",
    previous: "Сохранённый текст", current: "Файл на диске", checked: "Проверен", imported: "Импортирован",
    shareDoc: "Я проверил документ и разрешаю включать его в пакеты для передачи", remainsPrivate: "Приватно до разрешения передачи",
    target: "ИИ-инструмент", goal: "Цель сессии", purpose: "Что вы хотите сделать?", suggest: "Подобрать контекст",
    kinds: { continue: "Продолжить разработку", fix: "Исправить ошибку", architecture: "Изучить архитектуру", review: "Провести ревью", docs: "Подготовить документацию" },
    selected: "Включённые записи", excluded: "Исключённые записи", privateCount: "Приватные или без разрешения", otherCount: "Вне подбора или лимита размера",
    reason: { instruction: "Утверждённая инструкция проекта", match: "Совпадает с целью", pinned: "Закреплена в памяти", category: "Подходящая категория" },
    noSelected: "Пакет содержит сведения о проекте. Чтобы добавить записи, проверьте разрешения в памяти.",
    copy: "Скопировать контекст", saveFile: "Сохранить файл контекста", copied: "Контекст скопирован", saved: "Файл контекста сохранён",
    draft: "Открыть редактор Scheduler", draftHint: "В редакторе потребуется отдельное согласие на передачу контекста.",
    runSource: "Взять последний завершённый результат Scheduler", memorySource: "Взять запись памяти", noRun: "Завершённый результат Scheduler недоступен.",
    runReview: "Просмотреть и отредактировать результат", confirmNote: "Сохранить как приватную запись",
  },
} as const;
