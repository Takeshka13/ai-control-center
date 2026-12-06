import { formatBytes } from "@/lib/bytes";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import { Status } from "@/components/ui/status";
import type { Locale } from "@/state/snapshot";
import { timelineCopy } from "./copy";

type Project = {
  id: string;
  name: string;
  path: string;
  addedAt: number;
  exclusions: string;
  automatic: boolean;
  checkpoints: number;
  uniqueBytes: number;
  available: boolean;
};
type Checkpoint = {
  id: string;
  name: string;
  description: string;
  createdAt: number;
  kind: "manual" | "observed_activity" | "after_task" | "before_restore" | "scheduler";
  fileCount: number;
  bytes: number;
  gitCommit: string | null;
  session: string | null;
};
type FileInfo = { hash: string; size: number };
type Operation = {
  path: string;
  before: FileInfo | null;
  after: FileInfo | null;
};
type State = "added" | "changed" | "removed" | "unchanged";
type Diff = Record<State, number> & {
  files: (Operation & { status: State })[];
};
type TextDiff = {
  kind: "text" | "binary" | "too_large";
  lines: { kind: "same" | "added" | "removed"; text: string }[];
};
type Plan = { id: string; operations: Operation[]; skipped: number };
type Recovery = {
  id: string;
  backupId: string;
  attempted: number;
  operations: Operation[];
};
type Progress = {
  phase: string;
  files?: number;
  bytes?: number;
  error?: string | null;
};
type Copy = (typeof timelineCopy)[Locale];

const request = <T,>(op: string, args: Record<string, unknown> = {}) =>
  invoke<T>("time_machine", { action: { op, ...args } });

export function ProtectionSummary({ locale }: { locale: "en" | "ru" }) {
  const [projects, setProjects] = useState<Project[]>();
  useEffect(() => {
    let active = true;
    const refresh = () => { void request<Project[]>("projects").then((result) => {
      if (active) setProjects(result);
    }).catch(() => undefined); };
    refresh();
    const subscription = listen("acc://timeline/progress", ({ payload }) => {
      if ((payload as Progress).phase === "done") refresh();
    });
    return () => { active = false; void subscription.then((unlisten) => unlisten()).catch(() => undefined); };
  }, []);
  const ru = locale === "ru";
  return <Panel className="scheduler-panel">
    <h2><a href="#/time-machine">{ru ? "Защита проектов" : "Project protection"}</a></h2>
    {projects ? <p>{ru ? "Доступно" : "Available"} {projects.filter((project) => project.available).length} / {projects.length} · {ru ? "Контрольные точки" : "Checkpoints"} {projects.reduce((count, item) => count + item.checkpoints, 0)}</p> : <p>—</p>}
  </Panel>;
}
const button = "px-3 py-2";
const field =
  "w-full rounded-md border border-[var(--ds-control-border)] bg-background px-2 py-2";
const states = ["added", "changed", "removed", "unchanged"] as const;
const pageSize = 60;

function errorText(c: Copy, error: string) {
  return Object.hasOwn(c, error) ? c[error as keyof Copy] : c.error;
}

function Pages({
  length,
  c,
  children,
}: {
  length: number;
  c: Copy;
  children: (offset: number) => ReactNode;
}) {
  const [offset, setOffset] = useState(0);
  const page = Math.min(
    offset,
    Math.max(0, Math.ceil(length / pageSize) - 1) * pageSize,
  );
  return (
    <>
      {children(page)}
      {length > pageSize && (
        <div className="flex items-center gap-2">
          <Button
            className={button}
            variant="ghost"
            disabled={page === 0}
            onClick={() => setOffset(page - pageSize)}
          >
            {c.previous}
          </Button>
          <span>
            {page + 1}–{Math.min(length, page + pageSize)} / {length}
          </span>
          <Button
            className={button}
            variant="ghost"
            disabled={page + pageSize >= length}
            onClick={() => setOffset(page + pageSize)}
          >
            {c.next}
          </Button>
        </div>
      )}
    </>
  );
}

function Operations({ operations, c }: { operations: Operation[]; c: Copy }) {
  return (
    <Pages c={c} length={operations.length}>
      {(offset) => (
        <ul className="grid gap-1">
          {operations.slice(offset, offset + pageSize).map((op) => (
            <li key={op.path} className="flex flex-wrap gap-2">
              <Status
                tone={op.after ? (op.before ? "warning" : "success") : "danger"}
              >
                {op.after ? (op.before ? c.replace : c.create) : c.remove}
              </Status>
              <code className="break-all">{op.path}</code>
            </li>
          ))}
        </ul>
      )}
    </Pages>
  );
}

function ProjectTimeline({
  project,
  locale,
  revision,
  refresh,
  checkpoint,
}: {
  project: Project;
  locale: Locale;
  revision: number;
  refresh: () => void;
  checkpoint?: string;
}) {
  const c = timelineCopy[locale];
  const [history, setHistory] = useState<Checkpoint[]>([]);
  const [recoveries, setRecoveries] = useState<Recovery[]>([]);
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [exclusions, setExclusions] = useState(project.exclusions);
  const [automatic, setAutomatic] = useState(project.automatic);
  const [first, setFirst] = useState(checkpoint ?? "");
  const [second, setSecond] = useState("");
  const [diff, setDiff] = useState<Diff>();
  const [filter, setFilter] = useState<State | "all">("all");
  const [text, setText] = useState<{ path: string; result: TextDiff }>();
  const [selection, setSelection] = useState<string[]>([]);
  const [remove, setRemove] = useState(false);
  const [plan, setPlan] = useState<Plan>();
  const [confirmed, setConfirmed] = useState(false);
  const [removeConfirmed, setRemoveConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const date = new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeStyle: "short",
  });
  const selected = history.find((item) => item.id === first) ?? history[0];
  const left = selected?.id;
  const right = history.some((item) => item.id === second) ? second : null;
  const removeRequired = plan?.operations.some((item) => !item.after);
  const records =
    diff?.files.filter((item) => filter === "all" || item.status === filter) ??
    [];
  const info = (item: FileInfo | null) =>
    item ? `${formatBytes(item.size, locale)} · ${item.hash}` : "—";

  useEffect(() => {
    let active = true;
    void Promise.all([
      request<Checkpoint[]>("history", { project: project.id }),
      request<Recovery[]>("recoveries", { project: project.id }),
    ]).then(
      ([checkpoints, repairs]) => {
        if (active) {
          setHistory(checkpoints);
          setRecoveries(repairs);
        }
      },
      (failure: unknown) => {
        if (active) setError(String(failure));
      },
    );
    return () => {
      active = false;
    };
  }, [project.id, revision]);

  function invalidate() {
    setDiff(undefined);
    setText(undefined);
    setSelection([]);
    setPlan(undefined);
  }
  async function act(work: () => Promise<void>) {
    setBusy(true);
    setError("");
    try {
      await work();
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  }
  function preview(files: string[] | null) {
    if (!left) return;
    void act(async () => {
      setPlan(undefined);
      setConfirmed(false);
      setRemoveConfirmed(false);
      setPlan(
        await request<Plan>("preview", {
          project: project.id,
          checkpoint: left,
          selected: files,
          remove,
        }),
      );
    });
  }

  return (
    <>
      {error && (
        <p role="alert" className="text-[var(--ds-danger)]">
          {errorText(c, error)}
        </p>
      )}
      <Panel className="grid gap-3">
        <h2 className="panel-title">{c.scope}</h2>
        <code className="break-all">
          {project.path.replace(/^\\\\\?\\/, "")}
        </code>
        <div className="flex flex-wrap gap-3">
          <Status tone={project.available ? "success" : "warning"}>
            {project.available ? c.ready : c.offline}
          </Status>
          <span>
            {c.addedOn} {date.format(project.addedAt)}
          </span>
          <span>
            {c.history} {project.checkpoints}
          </span>
          <span>
            {c.storage} {formatBytes(project.uniqueBytes, locale)}
          </span>
        </div>
        <p className="panel-note">{c.defaultRules}</p>
        <label>
          {c.extra}
          <textarea
            className={field}
            rows={2}
            maxLength={8192}
            value={exclusions}
            onChange={(event) => setExclusions(event.currentTarget.value)}
          />
        </label>
        <label className="flex gap-2">
          <input
            type="checkbox"
            checked={automatic}
            onChange={(event) => setAutomatic(event.currentTarget.checked)}
          />
          {c.automatic}
        </label>
        <p className="panel-note">{c.autoHint}</p>
        <div>
          <Button
            className={button}
            variant="ghost"
            disabled={
              busy ||
              (exclusions === project.exclusions &&
                automatic === project.automatic)
            }
            onClick={() =>
              void act(async () => {
                await request("settings", {
                  project: project.id,
                  exclusions,
                  automatic,
                });
                invalidate();
                refresh();
              })
            }
          >
            {c.save}
          </Button>
        </div>
      </Panel>
      <Panel className="grid gap-3">
        <h2 className="panel-title">{c.history}</h2>
        <form
          className="grid gap-2 min-[900px]:grid-cols-[1fr_1fr_auto] items-end"
          onSubmit={(event) => {
            event.preventDefault();
            void act(async () => {
              setFirst(
                await request<string>("capture", {
                  project: project.id,
                  name,
                  description,
                }),
              );
              setName("");
              setDescription("");
              invalidate();
              refresh();
            });
          }}
        >
          <label>
            {c.name}
            <input
              className={field}
              value={name}
              onChange={(event) => setName(event.currentTarget.value)}
              required
              maxLength={80}
            />
          </label>
          <label>
            {c.description}
            <input
              className={field}
              value={description}
              onChange={(event) => setDescription(event.currentTarget.value)}
              maxLength={1000}
            />
          </label>
          <Button
            className={button}
            type="submit"
            disabled={busy || !project.available || !name.trim()}
          >
            {c.capture}
          </Button>
        </form>
        {history.length === 0 ? (
          <p className="panel-note">{c.empty}</p>
        ) : (
          <>
            <ol className="grid gap-1">
              {history.slice(0, 5).map((item) => <li key={item.id}>
                <Button type="button" variant="ghost" aria-pressed={left === item.id} className="w-full justify-between px-2 py-1 text-start" onClick={() => { setFirst(item.id); invalidate(); }}>
                  <span>{item.name || c[item.kind]}</span>
                  <span className="text-muted-foreground">{date.format(item.createdAt)} · {formatBytes(item.bytes, locale)}</span>
                </Button>
              </li>)}
            </ol>
            <div className="grid gap-2 min-[780px]:grid-cols-2">
              <label>
                {c.baseline}
                <select
                  className={field}
                  value={left}
                  onChange={(event) => {
                    setFirst(event.currentTarget.value);
                    invalidate();
                  }}
                >
                  {history.map((item) => (
                    <option key={item.id} value={item.id}>
                      {date.format(item.createdAt)} ·{" "}
                      {item.name || c[item.kind]}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                {c.compareTo}
                <select
                  className={field}
                  value={right ?? ""}
                  onChange={(event) => {
                    setSecond(event.currentTarget.value);
                    invalidate();
                  }}
                >
                  <option value="">{c.current}</option>
                  {history.map((item) => (
                    <option key={item.id} value={item.id}>
                      {date.format(item.createdAt)} ·{" "}
                      {item.name || c[item.kind]}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            {selected && (
              <div className="grid gap-1">
                <p>
                  {c[selected.kind]} · {selected.fileCount}{" "}
                  {c.files.toLowerCase()} ·{" "}
                  {formatBytes(selected.bytes, locale)}
                </p>
                {selected.description && <p>{selected.description}</p>}
                {selected.gitCommit && (
                  <p>
                    Git <code>{selected.gitCommit}</code>
                  </p>
                )}
                {selected.session && (
                  <p>
                    Codex <code>{selected.session}</code>
                  </p>
                )}
              </div>
            )}
            <div className="flex flex-wrap gap-2">
              <Button
                className={button}
                disabled={busy || !left || (!right && !project.available)}
                onClick={() =>
                  void act(async () => {
                    invalidate();
                    setDiff(
                      await request<Diff>("compare", {
                        project: project.id,
                        left,
                        right,
                      }),
                    );
                  })
                }
              >
                {c.compare}
              </Button>
              <Button
                className={button}
                variant="ghost"
                disabled={busy || !left}
                onClick={() => {
                  if (window.confirm(c.deleteConfirm))
                    void act(async () => {
                      await request("delete", {
                        project: project.id,
                        checkpoint: left,
                        confirm: true,
                      });
                      invalidate();
                      refresh();
                    });
                }}
              >
                {c.delete}
              </Button>
            </div>
          </>
        )}
      </Panel>
      {diff && (
        <Panel className="grid gap-3">
          <h2 className="panel-title">{c.delta}</h2>
          <div className="flex flex-wrap gap-2">
            <Button
              className={button}
              variant="ghost"
              aria-pressed={filter === "all"}
              onClick={() => setFilter("all")}
            >
              {c.list} {diff.files.length}
            </Button>
            {states.map((state) => (
              <Button
                key={state}
                className={button}
                variant="ghost"
                aria-pressed={filter === state}
                onClick={() => setFilter(state)}
              >
                {c[state]} {diff[state]}
              </Button>
            ))}
          </div>
          <Pages key={filter} length={records.length} c={c}>
            {(offset) => (
              <ul className="grid gap-2">
                {records.slice(offset, offset + pageSize).map((item) => (
                  <li
                    key={item.path}
                    className="grid gap-1 border-b border-border pb-2"
                  >
                    <label className="flex min-w-0 flex-wrap items-center gap-2">
                      {!right && item.status !== "unchanged" && (
                        <input
                          type="checkbox"
                          aria-label={`${c.addTo} ${item.path}`}
                          checked={selection.includes(item.path)}
                          onChange={(event) => {
                            setSelection(
                              event.currentTarget.checked
                                ? [...selection, item.path]
                                : selection.filter(
                                    (path) => path !== item.path,
                                  ),
                            );
                            setPlan(undefined);
                          }}
                        />
                      )}
                      <Status>{c[item.status]}</Status>
                      <code className="break-all">{item.path}</code>
                    </label>
                    <details>
                      <summary>
                        {c.old} / {c.fresh}
                      </summary>
                      <p className="break-all">
                        {c.old} · {info(item.before)}
                      </p>
                      <p className="break-all">
                        {c.fresh} · {info(item.after)}
                      </p>
                      {item.status !== "unchanged" && (
                        <Button
                          className={button}
                          variant="ghost"
                          disabled={busy}
                          onClick={() =>
                            void act(async () => {
                              setText({
                                path: item.path,
                                result: await request<TextDiff>("text", {
                                  project: project.id,
                                  left,
                                  right,
                                  path: item.path,
                                }),
                              });
                            })
                          }
                        >
                          {c.text}
                        </Button>
                      )}
                      {text?.path === item.path &&
                        (text.result.kind === "text" ? (
                          <pre className="max-h-80 overflow-auto rounded-md border border-border p-2">
                            {text.result.lines.map((line, i) => (
                              <span
                                className={`block whitespace-pre-wrap break-all ${line.kind === "added" ? "text-[var(--ds-success)]" : line.kind === "removed" ? "text-[var(--ds-danger)]" : ""}`}
                                key={i}
                              >
                                {line.kind === "added"
                                  ? "+ "
                                  : line.kind === "removed"
                                    ? "− "
                                    : "  "}
                                {line.text}
                              </span>
                            ))}
                          </pre>
                        ) : (
                          <p>
                            {text.result.kind === "binary"
                              ? c.binary
                              : c.tooLarge}
                          </p>
                        ))}
                    </details>
                  </li>
                ))}
              </ul>
            )}
          </Pages>
        </Panel>
      )}
      {left && (
        <Panel className="grid gap-3">
          <h2 className="panel-title">{c.preview}</h2>
          <label className="flex gap-2">
            <input
              type="checkbox"
              checked={remove}
              onChange={(event) => {
                setRemove(event.currentTarget.checked);
                setPlan(undefined);
              }}
            />
            {c.protectNew}
          </label>
          <div className="flex flex-wrap gap-2">
            <Button
              className={button}
              disabled={busy || !project.available}
              onClick={() => preview(null)}
            >
              {c.previewAll}
            </Button>
            <Button
              className={button}
              variant="ghost"
              disabled={busy || !project.available || selection.length === 0}
              onClick={() => preview(selection)}
            >
              {c.previewSelection} ({selection.length})
            </Button>
          </div>
          {plan && (
            <>
              <p>
              {c.skipped} {plan.skipped} · {c.files}{" "}
                {plan.operations.length}
              </p>
              {plan.operations.length === 0 ? (
                <p>{c.noOperations}</p>
              ) : (
                <>
                  <Operations
                    key={plan.id}
                    operations={plan.operations}
                    c={c}
                  />
                  <label className="flex gap-2">
                    <input
                      type="checkbox"
                      checked={confirmed}
                      onChange={(event) =>
                        setConfirmed(event.currentTarget.checked)
                      }
                    />
                    {c.confirm}
                  </label>
                  {removeRequired && (
                    <label className="flex gap-2">
                      <input
                        type="checkbox"
                        checked={removeConfirmed}
                        onChange={(event) =>
                          setRemoveConfirmed(event.currentTarget.checked)
                        }
                      />
                      {c.confirmRemove}
                    </label>
                  )}
                  <div>
                    <Button
                      className={button}
                      disabled={
                        busy ||
                        !confirmed ||
                        Boolean(removeRequired && !removeConfirmed)
                      }
                      onClick={() =>
                        void act(async () => {
                          setPlan(undefined);
                          try {
                            await request("restore", {
                              token: plan.id,
                              confirm: confirmed,
                              remove_confirmed: removeConfirmed,
                            });
                          } finally {
                            invalidate();
                            refresh();
                          }
                        })
                      }
                    >
                      {c.restore}
                    </Button>
                  </div>
                </>
              )}
            </>
          )}
        </Panel>
      )}
      {recoveries.map((record) => (
        <Panel key={record.id} className="grid gap-3">
          <h2 className="panel-title">{c.recovery}</h2>
          <p>
            {c.backup} <code>{record.backupId}</code> · {c.attempts}{" "}
            {record.attempted}
          </p>
          <Operations
            c={c}
            operations={record.operations
              .slice(0, record.attempted)
              .reverse()
              .map((op) => ({ ...op, before: op.after, after: op.before }))}
          />
          <div>
            <Button
              className={button}
              disabled={busy}
              onClick={() => {
                if (window.confirm(c.rollbackConfirm))
                  void act(async () => {
                    try {
                      await request("rollback", {
                        project: project.id,
                        recovery: record.id,
                        confirm: true,
                      });
                    } finally {
                      invalidate();
                      refresh();
                    }
                  });
              }}
            >
              {c.rollback}
            </Button>
          </div>
        </Panel>
      ))}
    </>
  );
}

export function TimeMachinePage({ locale }: { locale: Locale }) {
  const c = timelineCopy[locale];
  const [link] = useState(() => new URLSearchParams(window.location.hash.split("?")[1]));
  const [projects, setProjects] = useState<Project[]>([]);
  const [id, setId] = useState(link.get("project") ?? "");
  const [revision, setRevision] = useState(0);
  const [error, setError] = useState("");
  const [progress, setProgress] = useState<Progress>();
  const [picking, setPicking] = useState(false);
  const project = projects.find((item) => item.id === id) ?? projects[0];
  const refresh = useCallback(() => setRevision((value) => value + 1), []);

  useEffect(() => {
    let active = true;
    void request<Project[]>("projects").then(
      (items) => {
        if (active) {
          setProjects(items);
          setError("");
        }
      },
      (failure: unknown) => {
        if (active) setError(String(failure));
      },
    );
    return () => {
      active = false;
    };
  }, [revision]);

  useEffect(() => {
    let active = true;
    const subscription = listen<Progress>(
      "acc://timeline/progress",
      ({ payload }) => {
        if (!active) return;
        if (payload.phase === "done") {
          setProgress(undefined);
          refresh();
        } else setProgress(payload);
        if (payload.error) setError(payload.error);
      },
    );
    return () => {
      active = false;
      void subscription.then((unlisten) => unlisten()).catch(() => undefined);
    };
  }, [refresh]);

  return (
    <div className="grid gap-3">
      <Panel className="grid gap-3">
        <div className="flex flex-wrap items-end gap-2">
          {project && (
            <label className="min-w-0 grow">
              {c.project}
              <select
                className={field}
                value={project.id}
                onChange={(event) => setId(event.currentTarget.value)}
              >
                {projects.map((item) => (
                  <option key={item.id} value={item.id}>
                    {item.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          <Button
            className={button}
            disabled={picking}
            onClick={() => {
              setPicking(true);
              setError("");
              void invoke<Project | null>("timeline_pick_folder")
                .then(
                  (added) => {
                    if (added) {
                      setId(added.id);
                      refresh();
                    }
                  },
                  (failure: unknown) => setError(String(failure)),
                )
                .finally(() => setPicking(false));
            }}
          >
            {c.add}
          </Button>
          <Button className={button} variant="ghost" onClick={refresh}>
            {c.reload}
          </Button>
        </div>
        {!project && !error && <p className="panel-note">{c.none}</p>}
        {progress && progress.phase !== "unavailable" && (
          <p role="status">
            {c.progress} · {c.files} {progress.files ?? 0} ·{" "}
            {formatBytes(progress.bytes ?? 0, locale)}
          </p>
        )}
        {error && (
          <p role="alert" className="text-[var(--ds-danger)]">
            {errorText(c, error)}
          </p>
        )}
      </Panel>
      {project && (
        <ProjectTimeline
          key={project.id}
          project={project}
          locale={locale}
          revision={revision}
          refresh={refresh}
          checkpoint={project.id === link.get("project") ? link.get("checkpoint") ?? undefined : undefined}
        />
      )}
    </div>
  );
}
