import { formatBytes } from "@/lib/bytes";
import { Activity, RefreshCw, Workflow } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import { Status } from "@/components/ui/status";
import {
  filterProviders,
  sessionTree,
  type Filter,
  type McpCall,
  type ProviderStatus,
  type QuotaWindow,
  type Session,
  type SessionNode,
  type Sort,
  type Tokens,
  type Tool,
} from "@/state/providers";
import type { Locale } from "@/state/snapshot";
import type { useProviders } from "@/state/use-providers";
import { taskMessages } from "./messages";

type Copy = (typeof taskMessages)[Locale];
type Format = ReturnType<typeof formatting>;

const tone = {
  unavailable: "neutral",
  unknown: "neutral",
  installed: "neutral",
  running: "success",
  idle: "neutral",
  active: "success",
  error: "danger",
  stale: "warning",
} as const;

function formatting(locale: Locale) {
  const number = new Intl.NumberFormat(locale, { maximumFractionDigits: 2 });
  const date = new Intl.DateTimeFormat(locale, {
    dateStyle: "short",
    timeStyle: "medium",
  });
  const percent = new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: 2,
  });
  const copy = taskMessages[locale];
  return {
    number: (value: number | null | undefined) =>
      value == null ? copy.unknownData : number.format(value),
    percent: (value: number | null | undefined) =>
      value == null ? copy.unknownData : percent.format(value / 100),
    time: (value: number | null | undefined) =>
      value == null || !Number.isFinite(new Date(value).valueOf())
        ? copy.unknownData
        : date.format(value),
    memory: (value: number | null | undefined) =>
      value == null ? copy.unknownData : formatBytes(value, locale),
    duration: (value: number | null | undefined) =>
      value == null
        ? copy.unknownData
        : `${number.format(value / 1000)} ${locale === "ru" ? "с" : "s"}`,
  };
}

const formatters = { en: formatting("en"), ru: formatting("ru") };

function Badge({ status, copy }: { status: ProviderStatus; copy: Copy }) {
  return <Status tone={tone[status]}>{copy.statuses[status]}</Status>;
}

function Pair({ name, value }: { name: string; value: string }) {
  return (
    <div className="data-row">
      <dt>{name}</dt>
      <dd>{value}</dd>
    </div>
  );
}

function TokenBlock({
  heading,
  tokens,
  copy,
  format,
}: {
  heading: string;
  tokens: Tokens | null;
  copy: Copy;
  format: Format;
}) {
  return (
    <div className="task-data-block">
      <h4>{heading}</h4>
      {!tokens ? (
        <p>{copy.unknownData}</p>
      ) : (
        <dl className="data-list">
          <Pair name={copy.input} value={format.number(tokens.input)} />
          <Pair name={copy.cached} value={format.number(tokens.cachedInput)} />
          <Pair name={copy.output} value={format.number(tokens.output)} />
          <Pair name={copy.total} value={format.number(tokens.total)} />
        </dl>
      )}
    </div>
  );
}

function QuotaBlock({
  window,
  title,
  copy,
  format,
}: {
  window: QuotaWindow | null;
  title: string;
  copy: Copy;
  format: Format;
}) {
  return (
    <div className="task-data-block">
      <h4>
        {title}
        {window?.windowMinutes != null
          ? ` · ${format.number(window.windowMinutes)} ${copy.minutes}`
          : ""}
      </h4>
      {window ? (
        <dl className="data-list">
          <Pair name={copy.used} value={format.percent(window.usedPercent)} />
          <Pair
            name={copy.remaining}
            value={format.percent(window.remainingPercent)}
          />
          <Pair name={copy.resets} value={format.time(window.resetsAt)} />
        </dl>
      ) : (
        <p>{copy.unknownData}</p>
      )}
    </div>
  );
}

function SessionDetails({
  session,
  copy,
  format,
}: {
  session: Session;
  copy: Copy;
  format: Format;
}) {
  const issue = session.task.error as keyof Copy["issues"] | null;
  return (
    <div className="session-details">
      <dl className="data-list">
        <Pair name={copy.model} value={session.model ?? copy.unknownData} />
        <Pair name={copy.project} value={session.project ?? copy.unknownData} />
        <Pair
          name={copy.version}
          value={session.engineVersion ?? copy.unknownData}
        />
        <Pair name={copy.recordedAt} value={format.time(session.updatedAt)} />
        <Pair name={copy.started} value={format.time(session.task.startedAt)} />
        <Pair name={copy.ended} value={format.time(session.task.endedAt)} />
        <Pair
          name={copy.duration}
          value={format.duration(session.task.durationMs)}
        />
        {issue && (
          <Pair
            name={copy.issue}
            value={copy.issues[issue] ?? copy.statuses.error}
          />
        )}
      </dl>
      <div className="task-data-grid">
        <TokenBlock
          heading={copy.totalUsage}
          tokens={session.totalTokens}
          copy={copy}
          format={format}
        />
        <TokenBlock
          heading={copy.turnUsage}
          tokens={session.task.tokens}
          copy={copy}
          format={format}
        />
      </div>
      <p className="task-details-label">
        {copy.limits}
        {session.limits ? ` · ${format.time(session.limits.observedAt)}` : ""}
      </p>
      <div className="task-data-grid">
        <QuotaBlock
          window={session.limits?.primary ?? null}
          title={copy.primary}
          copy={copy}
          format={format}
        />
        <QuotaBlock
          window={session.limits?.secondary ?? null}
          title={copy.secondary}
          copy={copy}
          format={format}
        />
      </div>
    </div>
  );
}

function AgentNode({
  node,
  copy,
  format,
}: {
  node: SessionNode;
  copy: Copy;
  format: Format;
}) {
  const { session, children } = node;
  const title = session.current
    ? copy.current
    : session.parentId
      ? (session.role ?? copy.child)
      : (session.project ?? copy.root);
  return (
    <li className="agent-node">
      <details open={session.current || undefined}>
        <summary>
          <span>{title}</span>{" "}
          <Badge status={session.task.status} copy={copy} />
          {session.model && <small>{session.model}</small>}
        </summary>
        <SessionDetails session={session} copy={copy} format={format} />
      </details>
      {children.length > 0 && (
        <ul aria-label={copy.agentTree} className="agent-children">
          {children.map((child) => (
            <AgentNode
              key={child.session.id}
              node={child}
              copy={copy}
              format={format}
            />
          ))}
        </ul>
      )}
    </li>
  );
}

function RecordedCall({
  call,
  copy,
  format,
}: {
  call: McpCall;
  copy: Copy;
  format: Format;
}) {
  return (
    <li className="mcp-call">
      <details>
        <summary>
          <span>{call.model ?? copy.externalCall}</span>{" "}
          {call.status === "idle" ? (
            <Status tone="success">{copy.completed}</Status>
          ) : (
            <Badge status={call.status} copy={copy} />
          )}
          {call.httpStatus && <small>HTTP {call.httpStatus}</small>}
        </summary>
        <dl className="data-list">
          <Pair name={copy.started} value={format.time(call.startedAt)} />
          <Pair name={copy.ended} value={format.time(call.finishedAt)} />
          <Pair name={copy.duration} value={format.duration(call.durationMs)} />
        </dl>
        <TokenBlock
          heading={copy.callUsage}
          tokens={call.tokens}
          copy={copy}
          format={format}
        />
      </details>
    </li>
  );
}

function ToolCard({
  tool,
  copy,
  format,
}: {
  tool: Tool;
  copy: Copy;
  format: Format;
}) {
  const resources = tool.resources;
  const usage = tool.serviceUsage;
  const tree = tool.sessions ? sessionTree(tool.sessions) : [];
  const calls = tool.calls ?? [];
  return (
    <Panel className="provider-card" data-tool={tool.id} aria-label={tool.name}>
      <div className="provider-card-title">
        <h2>{tool.name}</h2>
        {tool.version && (
          <span className="version-number">v{tool.version}</span>
        )}
      </div>
      <dl className="provider-state">
        <div>
          <dt>{copy.install}</dt>
          <dd>
            <Badge status={tool.installation} copy={copy} />
          </dd>
        </div>
        <div>
          <dt>{copy.process}</dt>
          <dd>
            <Badge status={tool.processStatus} copy={copy} />
          </dd>
        </div>
        <div>
          <dt>{copy.task}</dt>
          <dd>
            <Badge status={tool.taskStatus} copy={copy} />
          </dd>
        </div>
      </dl>
      <dl className="provider-resources">
        <div>
          <dt>{copy.cpu}</dt>
          <dd>{format.percent(resources?.cpuPercent)}</dd>
        </div>
        <div>
          <dt>{copy.ram}</dt>
          <dd>{format.memory(resources?.memoryBytes)}</dd>
        </div>
        <div>
          <dt>{copy.process}</dt>
          <dd>{format.number(resources?.count)}</dd>
        </div>
      </dl>
      {resources &&
        (resources.cpuSamples !== resources.count ||
          resources.memorySamples !== resources.count) && (
          <p className="provider-note">
            {copy.coverage} · {resources.cpuSamples}/{resources.count} ·{" "}
            {resources.memorySamples}/{resources.count}
          </p>
        )}
      {tool.capabilities.sessions && (
        <div className="provider-section">
          <h3>
            {copy.sessions}
            {tool.sessions ? ` · ${tool.sessions.length}` : ""}
          </h3>
          {tree.length ? (
            <>
              <ul className="agent-list" aria-label={copy.agentTree}>
                {tree.slice(0, 3).map((node) => (
                  <AgentNode
                    key={node.session.id}
                    node={node}
                    copy={copy}
                    format={format}
                  />
                ))}
              </ul>
              {tree.length > 3 && (
                <details className="task-more">
                  <summary>
                    {copy.moreSessions} · {tree.length - 3}
                  </summary>
                  <ul className="agent-list">
                    {tree.slice(3).map((node) => (
                      <AgentNode
                        key={node.session.id}
                        node={node}
                        copy={copy}
                        format={format}
                      />
                    ))}
                  </ul>
                </details>
              )}
            </>
          ) : (
            <p className="provider-note">
              {tool.sessions ? copy.emptySessions : copy.unknownData}
            </p>
          )}
        </div>
      )}
      {tool.capabilities.mcpCalls && (
        <div className="provider-section">
          <h3>
            {copy.mcp}
            {tool.calls ? ` · ${tool.calls.length}` : ""}
          </h3>
          <p className="provider-note">{copy.mcpHint}</p>
          {usage && (
            <details className="mcp-usage">
              <summary>
                {copy.serviceUsage}
                {usage.range ? ` · ${usage.range}` : ""}
              </summary>
              <dl className="data-list">
                <Pair
                  name={copy.reportAt}
                  value={format.time(usage.observedAt)}
                />
                <Pair
                  name={copy.requests}
                  value={format.number(usage.requests)}
                />
                <Pair
                  name={copy.success}
                  value={format.percent(usage.successRate)}
                />
                <Pair
                  name={copy.input}
                  value={format.number(usage.inputTokens)}
                />
                <Pair
                  name={copy.output}
                  value={format.number(usage.outputTokens)}
                />
              </dl>
            </details>
          )}
          {calls.length ? (
            <>
              <ul className="agent-list">
                {calls.slice(0, 3).map((call, index) => (
                  <RecordedCall
                    key={`${call.finishedAt}-${index}`}
                    call={call}
                    copy={copy}
                    format={format}
                  />
                ))}
              </ul>
              {calls.length > 3 && (
                <details className="task-more">
                  <summary>
                    {copy.moreCalls} · {calls.length - 3}
                  </summary>
                  <ul className="agent-list">
                    {calls.slice(3).map((call, index) => (
                      <RecordedCall
                        key={`${call.finishedAt}-${index}`}
                        call={call}
                        copy={copy}
                        format={format}
                      />
                    ))}
                  </ul>
                </details>
              )}
            </>
          ) : (
            <p className="provider-note">{copy.unknownData}</p>
          )}
        </div>
      )}
      <details className="provider-source">
        <summary>{copy.source}</summary>
        <dl className="data-list">
          <Pair name={copy.updated} value={format.time(tool.updatedAt)} />
          <Pair
            name={copy.confidence}
            value={
              tool.confidence === "observed"
                ? copy.observed
                : copy.statuses.unknown
            }
          />
        </dl>
        <p>
          {tool.sources
            .map((source) => copy.sources[source as keyof Copy["sources"]])
            .filter(Boolean)
            .join(" · ") || copy.unknownData}
        </p>
        <ul className="capability-list">
          {Object.keys(copy.features).map((feature) => (
            <li key={feature}>
              {copy.features[feature as keyof Copy["features"]]} ·{" "}
              {tool.capabilities[feature] ? copy.supported : copy.unknownData}
            </li>
          ))}
        </ul>
      </details>
    </Panel>
  );
}

export function TaskManager({
  locale,
  feed,
}: {
  locale: Locale;
  feed: ReturnType<typeof useProviders>;
}) {
  const [filter, setFilter] = useState<Filter>("detected");
  const [sort, setSort] = useState<Sort>("activity");
  const copy = taskMessages[locale];
  const format = formatters[locale];
  const { snapshot, error, refreshing, refresh } = feed;
  const tools = snapshot?.tools ?? [];
  const visible = filterProviders(tools, filter, sort);
  return (
    <div className="task-manager">
      <div className="dashboard-context">
        <p>{copy.intro}</p>
        <div className="task-actions">
          <span>
            {copy.updated} · {format.time(snapshot?.updatedAt)}
          </span>
          <Button
            type="button"
            className="task-refresh"
            variant="ghost"
            onClick={() => void refresh()}
            disabled={refreshing}
          >
            <RefreshCw size={15} aria-hidden="true" />
            {refreshing ? copy.refreshing : copy.refresh}
          </Button>
        </div>
      </div>
      {error && (
        <p className="settings-notice" role="alert">
          {copy.error}
        </p>
      )}
      <Panel className="provider-overview">
        <Workflow size={19} aria-hidden="true" />
        <dl>
          <div>
            <dt>{copy.detected}</dt>
            <dd>
              {format.number(
                snapshot
                  ? tools.filter((tool) => tool.installation === "installed")
                      .length
                  : null,
              )}
            </dd>
          </div>
          <div>
            <dt>{copy.running}</dt>
            <dd>
              {format.number(
                snapshot
                  ? tools.filter((tool) => tool.processStatus === "running")
                      .length
                  : null,
              )}
            </dd>
          </div>
          <div>
            <dt>{copy.active}</dt>
            <dd>
              {format.number(
                snapshot
                  ? tools.filter((tool) => tool.taskStatus === "active").length
                  : null,
              )}
            </dd>
          </div>
        </dl>
      </Panel>
      <div className="task-controls">
        <label>
          {copy.filter}
          <select
            value={filter}
            onChange={(event) => setFilter(event.currentTarget.value as Filter)}
          >
            <option value="detected">{copy.detected}</option>
            <option value="all">{copy.all}</option>
            <option value="running">{copy.running}</option>
            <option value="active">{copy.active}</option>
          </select>
        </label>
        <label>
          {copy.sort}
          <select
            value={sort}
            onChange={(event) => setSort(event.currentTarget.value as Sort)}
          >
            <option value="activity">{copy.activity}</option>
            <option value="name">{copy.name}</option>
            <option value="cpu">{copy.cpu}</option>
            <option value="memory">{copy.ram}</option>
          </select>
        </label>
      </div>
      {visible.length ? (
        <div className="provider-grid">
          {visible.map((tool) => (
            <ToolCard key={tool.id} tool={tool} copy={copy} format={format} />
          ))}
        </div>
      ) : (
        <Panel>{snapshot ? copy.none : copy.unknownData}</Panel>
      )}
    </div>
  );
}

export function TaskSummary({
  locale,
  snapshot,
}: {
  locale: Locale;
  snapshot: ReturnType<typeof useProviders>["snapshot"];
}) {
  const copy = taskMessages[locale];
  const format = formatters[locale];
  const tools = snapshot?.tools;
  const sessions = tools?.flatMap((tool) => tool.sessions ?? []);
  const latestQuota = sessions?.reduce<Session["limits"]>((latest, session) => {
    const reading = session.limits;
    return reading && (!latest || reading.observedAt > latest.observedAt) ? reading : latest;
  }, null);
  return (
    <Panel className="task-summary" aria-labelledby="task-summary">
      <h2 id="task-summary" className="panel-title">
        <Activity size={17} aria-hidden="true" />
        {copy.inventory}
      </h2>
      <dl>
        <div>
          <dt>{copy.detected}</dt>
          <dd>
            {format.number(
              tools?.filter((tool) => tool.installation === "installed").length,
            )}
          </dd>
        </div>
        <div>
          <dt>{copy.running}</dt>
          <dd>
            {format.number(
              tools?.filter((tool) => tool.processStatus === "running").length,
            )}
          </dd>
        </div>
        <div>
          <dt>{locale === "ru" ? "Активные сессии" : "Active AI sessions"}</dt>
          <dd>
            {format.number(
              sessions && new Set(sessions.filter((session) => session.task.status === "active").map((session) => session.id)).size,
            )}
          </dd>
        </div>
        <div>
          <dt>{locale === "ru" ? "Наблюдаемая квота Codex" : "Observed Codex quota"}</dt>
          <dd>{latestQuota ? [latestQuota.primary,latestQuota.secondary].filter((item) => item?.usedPercent != null)
            .map((item) => format.percent(item?.usedPercent)).join(" / ") || copy.unknownData : copy.unknownData}</dd>
          {latestQuota && <dt>{format.time(latestQuota.observedAt)}</dt>}
        </div>
      </dl>
      <a href="#/task-manager">{copy.open}</a>
    </Panel>
  );
}
