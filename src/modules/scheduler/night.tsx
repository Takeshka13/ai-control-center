import { useState, type FormEvent } from "react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import type { Locale } from "@/state/snapshot";
import type { Comparison, NightReport, View } from "./types";

const text = {
  en: {
    title: "Night automation", enable: "Enable scheduled night runs", from: "Start (local)", until: "End (local)",
    jobs: "Maximum attempts per night", limit: "Maximum minutes per night", pause: "Seconds between runs",
    rule: "Runs approved tasks in sequence while the PC is awake. Confirmed quota is required. Editing a task removes its night approval.",
    approved: "Approved tasks", none: "Enable automatic execution on a task to approve it here.", save: "Save night plan",
    report: "Morning report", empty: "No night runs recorded.", planned: "Planned", complete: "Completed", errors: "Errors",
    interrupted: "Interrupted", remaining: "Remaining", duration: "Run time (seconds)", model: "Models",
    tokens: "Observed tokens", checkpoints: "Checkpoints", stop: "Stop reason", unknown: "Unavailable",
    changes: "Project changes", changesDetail: "No recorded workspace comparison.",
    added: "Added", changed: "Modified", removed: "Deleted", compare: "Open comparison in AI TimeMachine", preview: "Open the comparison for the full file list.",
    copy: "Copy report", export: "Export Markdown", copied: "Copied", copyFailed: "Could not copy the report.",
    reasons: { restart: "Application restart", job_limit: "Attempt cap reached", time_limit: "Time limit reached",
      approval_unsupported: "Approval required", interrupted: "Interrupted", checkpoint: "Checkpoint failed",
      executor: "Executor unavailable", protocol: "Protocol interrupted", codex_failed: "Codex failure", window_ended: "Window ended" },
  },
  ru: {
    title: "Ночная автоматизация", enable: "Включить ночное расписание", from: "Начало (местное)", until: "Конец (местное)",
    jobs: "Максимум попыток за ночь", limit: "Максимум минут за ночь", pause: "Секунд между запусками",
    rule: "Разрешённые задания выполняются по очереди, пока ПК активен. Нужна подтверждённая квота. Изменение задания снимает разрешение на ночной запуск.",
    approved: "Разрешённые задания", none: "Включите автоматизацию у задания, чтобы выбрать его здесь.", save: "Сохранить ночное расписание",
    report: "Утренний отчёт", empty: "Ночных запусков пока нет.", planned: "Запланировано", complete: "Завершено", errors: "Ошибки",
    interrupted: "Прервано", remaining: "Осталось", duration: "Время выполнения (секунды)", model: "Модели",
    tokens: "Наблюдаемые токены", checkpoints: "Контрольные точки", stop: "Причина остановки", unknown: "Недоступно",
    changes: "Изменения проектов", changesDetail: "Сравнения файлов проекта нет.",
    added: "Добавлено", changed: "Изменено", removed: "Удалено", compare: "Открыть сравнение в AI TimeMachine", preview: "Полный список файлов доступен в сравнении.",
    copy: "Копировать отчёт", export: "Экспорт Markdown", copied: "Скопировано", copyFailed: "Не удалось скопировать отчёт.",
    reasons: { restart: "Перезапуск приложения", job_limit: "Достигнут предел попыток", time_limit: "Истёк лимит времени",
      approval_unsupported: "Требуется подтверждение", interrupted: "Задание прервано", checkpoint: "Ошибка контрольной точки",
      executor: "Исполнитель недоступен", protocol: "Прервана связь с исполнителем", codex_failed: "Ошибка Codex", window_ended: "Временное окно закончилось" },
  },
};

const time = (minute: number) => `${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`;
const minute = (value: FormDataEntryValue | null) => {
  const [hours = 0, minutes = 0] = String(value).split(":").map(Number);
  return hours * 60 + minutes;
};
type Save = (fields: Record<string, unknown>) => void;

export function NightAutomation({ view, locale, busy, save }: { view: View; locale: Locale; busy: boolean; save: Save }) {
  const c = text[locale];
  const night = view.night;
  const eligible = view.jobs.filter((job) => job.automatic && ["queued", "scheduled", "paused", "requiresConfirmation", "waitingForQuota", "running"].includes(job.status));
  function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    const form = new FormData(e.currentTarget);
    save({
      settings: { enabled: form.has("enabled"), from: minute(form.get("from")), until: minute(form.get("until")),
        maxJobs: Number(form.get("jobs")), maxMinutes: Number(form.get("limit")), pauseSeconds: Number(form.get("pause")) },
      jobs: form.getAll("approved").map(Number),
    });
  }
  return <Panel className="scheduler-panel">
    <h2>{c.title}</h2><p>{c.rule}</p>
    <form className="scheduler-form" onSubmit={submit}>
      <label className="scheduler-wide"><span><input type="checkbox" name="enabled" defaultChecked={night.enabled} /> {c.enable}</span></label>
      <label>{c.from}<input type="time" required name="from" defaultValue={time(night.from)} /></label>
      <label>{c.until}<input type="time" required name="until" defaultValue={time(night.until)} /></label>
      <label>{c.jobs}<input type="number" min={1} max={25} name="jobs" required defaultValue={night.maxJobs} /></label>
      <label>{c.limit}<input type="number" min={1} max={480} name="limit" required defaultValue={night.maxMinutes} /></label>
      <label>{c.pause}<input type="number" min={15} max={3600} name="pause" required defaultValue={night.pauseSeconds} /></label>
      <fieldset className="scheduler-wide">
        <legend>{c.approved}</legend>
        {eligible.length ? eligible.map((job) => <label key={job.id}><span><input type="checkbox" name="approved" value={job.id} defaultChecked={view.nightJobs.includes(job.id)} /> {job.name}</span></label>) : <p>{c.none}</p>}
      </fieldset>
      <div className="scheduler-actions scheduler-wide"><Button type="submit" disabled={busy}>{c.save}</Button></div>
    </form>
    <MorningReport locale={locale} report={view.nightReport} />
  </Panel>;
}

function MorningReport({ locale, report }: { locale: Locale; report: NightReport | null }) {
  const c = text[locale];
  const [feedback, setFeedback] = useState("");
  if (!report) return <section><h3>{c.report}</h3><p>{c.empty}</p></section>;
  const date = String(report.night);
  const heading = `${c.report} · ${date.slice(0, 4)}-${date.slice(4, 6)}-${date.slice(6)}`;
  const reason = report.stop && Object.hasOwn(c.reasons, report.stop) ? c.reasons[report.stop as keyof typeof c.reasons] : c.unknown;
  const rows = [
    [c.planned, report.planned], [c.complete, report.completed], [c.errors, report.errors],
    [c.interrupted, report.interrupted], [c.remaining, report.remaining],
    [c.duration, Math.round(report.durationMs / 1000)], [c.model, report.models.join(", ") || c.unknown],
    [c.tokens, report.tokenTotal ?? c.unknown], [c.checkpoints, report.checkpointCount],
    [c.changes, report.comparisons.length || c.changesDetail], [c.stop, reason],
  ];
  const changes = report.comparisons.map((item) => {
    const header = `### ${c.checkpoints} ${item.checkpoint}\n`;
    if (!item.changes) return `${header}${c.changesDetail}`;
    const detail = Object.entries(fileCounts(locale, item.changes)).map(([label, count]) => `- ${label} — ${count}`).join("\n");
    const files = item.changes.files.map(([kind, path]) => `    ${kind}: ${JSON.stringify(path)}`).join("\n");
    return `${header}${detail}\n\n${files}${item.changes.truncated ? `\n\n${c.preview}` : ""}`;
  }).join("\n\n");
  const markdown = `# ${heading}\n\n${rows.map(([label, value]) => `- **${label}** — ${value}`).join("\n")}\n\n${changes}\n`;
  function download() {
    const url = URL.createObjectURL(new Blob([markdown], { type: "text/markdown" }));
    const link = document.createElement("a");
    link.href = url;
    link.download = `scheduler-${date}.md`;
    document.body.append(link);
    link.click();
    link.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  return <section className="scheduler-layout">
    <h3>{heading}</h3>
    <dl>{rows.map(([label, value]) => <div className="data-row" key={label}><dt>{label}</dt><dd>{value}</dd></div>)}</dl>
    {report.comparisons.map((comparison) => <ComparisonSummary key={comparison.checkpoint} comparison={comparison} locale={locale} />)}
    <div className="scheduler-actions">
      <Button onClick={() => {
        if (!navigator.clipboard) { setFeedback(c.copyFailed); return; }
        void navigator.clipboard.writeText(markdown).then(() => setFeedback(c.copied), () => setFeedback(c.copyFailed));
      }}>{c.copy}</Button>
      <Button onClick={download}>{c.export}</Button><span role="status">{feedback}</span>
    </div>
  </section>;
}

function fileCounts(locale: Locale, changes: NonNullable<Comparison["changes"]>) {
  const c = text[locale];
  return { [c.added]: changes.added, [c.changed]: changes.changed, [c.removed]: changes.removed };
}

export function ComparisonSummary({ comparison, locale }: { comparison: Comparison; locale: Locale }) {
  const c = text[locale];
  const {changes} = comparison;
  const params = new URLSearchParams({project: comparison.project, checkpoint: comparison.checkpoint});
  const labels = {added:c.added,changed:c.changed,removed:c.removed};
  return <section className="scheduler-layout">
    <h3>{c.changes}</h3>
    {changes ? <>
      <p>{Object.entries(fileCounts(locale, changes)).map(([label, count]) => `${label} ${count}`).join(" · ")}</p>
      <ul>{changes.files.map(([kind, path]) => <li key={path}>{labels[kind as keyof typeof labels]} · {path}</li>)}</ul>
      {changes.truncated && <p>{c.preview}</p>}
    </> : <p>{c.changesDetail}</p>}
    <a href={`#/time-machine?${params}`}>{c.compare}</a>
  </section>;
}
