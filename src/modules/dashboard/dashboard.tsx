import {
  CircuitBoard,
  Cpu,
  HardDrive,
  MemoryStick,
  Monitor,
  Smartphone,
  type LucideIcon,
} from "lucide-react";
import type { ReactNode } from "react";
import { Panel } from "@/components/ui/panel";
import { Status } from "@/components/ui/status";
import type { Locale } from "@/state/snapshot";
import type { Metric } from "@/state/telemetry";
import type { useTelemetry } from "@/state/use-telemetry";
import { messages } from "./messages";
import { TrendChart } from "./trend-chart";

function Resource({
  icon: Icon,
  label,
  value,
  detail,
  tone,
}: {
  icon: LucideIcon;
  label: string;
  value: string;
  detail: string;
  tone?: "cpu" | "ram";
}) {
  return (
    <Panel className="resource" data-resource={tone}>
      <h2>
        <Icon size={17} aria-hidden="true" />
        {label}
      </h2>
      <div className="resource-value">{value}</div>
      <p>{detail}</p>
    </Panel>
  );
}

const formatters = {
  en: createFormatters("en"),
  ru: createFormatters("ru"),
};

function createFormatters(locale: Locale) {
  return {
    number: new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }),
    percent: new Intl.NumberFormat(locale, {
      style: "percent",
      maximumFractionDigits: 1,
    }),
    time: new Intl.DateTimeFormat(locale, { timeStyle: "medium" }),
  };
}

function DataRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="data-row">
      <dt>{label}</dt>
      <dd>{value}</dd>
    </div>
  );
}

export function Dashboard({
  locale,
  interval,
  sample,
  history,
  status,
  summary,
}: ReturnType<typeof useTelemetry> & {
  locale: Locale;
  interval: number;
  summary?: ReactNode;
}) {
  const copy = messages[locale];
  const format = formatters[locale];
  const percentage = (value: number) => format.percent.format(value / 100);
  const read = <T,>(
    metric: Metric<T> | undefined,
    show: (value: T) => string = String,
  ) => (metric?.status === "available" ? show(metric.value) : copy.missing);

  function bytes(value: number) {
    return value >= 1024 ** 3
      ? `${format.number.format(value / 1024 ** 3)} ${copy.gib}`
      : `${format.number.format(value / 1024 ** 2)} ${copy.mib}`;
  }

  function uptime(seconds: number) {
    const days = Math.floor(seconds / 86400);
    const hours = Math.floor((seconds % 86400) / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    return [
      days ? `${days} ${copy.day}` : "",
      `${hours} ${copy.hour}`,
      `${minutes} ${copy.minute}`,
    ]
      .filter(Boolean)
      .join(" ");
  }

  const gpus = sample?.gpus.status === "available" ? sample.gpus.value : [];
  const gpu =
    gpus.find((gpu) => gpu.usagePercent.status === "available") ?? gpus[0];
  const cpu = read(sample?.cpu.usagePercent, percentage);
  const ram = read(sample?.memory.usedBytes, bytes);
  const ramPercent = history.at(-1)?.ram;
  const updated = sample?.measuredAtUnixMs;
  const measured =
    updated?.status === "available" ? new Date(updated.value) : null;
  const time =
    measured && Number.isFinite(measured.valueOf()) ? measured : null;
  const monitorTone = {
    live: "success",
    waiting: "neutral",
    stale: "warning",
    unavailable: "danger",
  } as const;

  return (
    <div className="dashboard">
      <div className="dashboard-context">
        <p>{copy.dashboardIntro}</p>
        <div className="telemetry-meta">
          <Status tone={monitorTone[status]}>
            {copy.telemetryStatus[status]}
          </Status>
          <span>
            {copy.measuredAt}{" "}
            {time ? (
              <time dateTime={time.toISOString()}>
                {format.time.format(time)}
              </time>
            ) : (
              "—"
            )}
          </span>
          <span className="refresh-label">
            {copy.every} {interval} {copy.seconds}
          </span>
        </div>
      </div>

      <div className="resources-grid">
        <Resource
          icon={Cpu}
          label={copy.cpu}
          value={cpu}
          detail={read(sample?.cpu.model)}
          tone="cpu"
        />
        <Resource
          icon={MemoryStick}
          label={copy.ram}
          value={ram}
          detail={`${copy.available} · ${read(sample?.memory.availableBytes, bytes)} / ${read(sample?.memory.totalBytes, bytes)}`}
          tone="ram"
        />
        <Resource
          icon={CircuitBoard}
          label={copy.gpu}
          value={read(gpu?.usagePercent, percentage)}
          detail={
            gpu
              ? read(gpu.name)
              : sample?.gpus.status === "available"
                ? copy.noGpus
                : copy.missing
          }
        />
        <Resource
          icon={CircuitBoard}
          label="VRAM"
          value={read(gpu?.vramUsedBytes, bytes)}
          detail={`${copy.vramTotal} · ${read(gpu?.vramTotalBytes, bytes)}`}
        />
      </div>

      <div className="trends-grid">
        <TrendChart
          history={history}
          series="cpu"
          locale={locale}
          value={cpu}
        />
        <TrendChart
          history={history}
          series="ram"
          locale={locale}
          value={ramPercent == null ? copy.missing : percentage(ramPercent)}
        />
      </div>

      <div className="details-grid">
        <Panel aria-labelledby="system-title">
          <h2 id="system-title" className="panel-title">
            <Monitor size={17} aria-hidden="true" />
            {copy.system}
          </h2>
          <dl className="data-list">
            <DataRow label={copy.os} value={read(sample?.system.osVersion)} />
            <DataRow
              label={copy.hostname}
              value={read(sample?.system.hostname)}
            />
            <DataRow
              label={copy.cores}
              value={`${read(sample?.cpu.physicalCores)} / ${read(sample?.cpu.logicalCores)}`}
            />
            <DataRow
              label={copy.uptime}
              value={read(sample?.system.uptimeSeconds, uptime)}
            />
            <DataRow
              label={copy.processes}
              value={read(sample?.processes, (items) =>
                format.number.format(items.length),
              )}
            />
          </dl>
        </Panel>
        <Panel aria-labelledby="disk-title">
          <h2 id="disk-title" className="panel-title">
            <HardDrive size={17} aria-hidden="true" />
            {copy.disks}
          </h2>
          {sample?.disks.status === "available" && sample.disks.value.length ? (
            <ul className="disk-list">
              {sample.disks.value.map((disk) => {
                const total =
                  disk.totalBytes.status === "available"
                    ? disk.totalBytes.value
                    : 0;
                const available =
                  disk.availableBytes.status === "available"
                    ? disk.availableBytes.value
                    : null;
                const used =
                  total > 0 && available !== null && available <= total
                    ? (1 - available / total) * 100
                    : null;
                return (
                  <li key={disk.mountPoint}>
                    <div className="disk-heading">
                      <strong>{disk.mountPoint}</strong>
                      {used !== null && <span>{percentage(used)}</span>}
                    </div>
                    {used !== null && (
                      <div
                        className="disk-meter"
                        role="meter"
                        aria-label={`${disk.mountPoint} ${copy.used}`}
                        aria-valuemin={0}
                        aria-valuemax={100}
                        aria-valuenow={Math.round(used)}
                      >
                        <span style={{ width: `${used}%` }} />
                      </div>
                    )}
                    <p>
                      {copy.available} · {read(disk.availableBytes, bytes)} /{" "}
                      {read(disk.totalBytes, bytes)}
                    </p>
                  </li>
                );
              })}
            </ul>
          ) : (
            <p className="panel-note">{copy.missing}</p>
          )}
        </Panel>
        <Panel aria-labelledby="connect-title">
          <h2 id="connect-title" className="panel-title">
            <Smartphone size={17} aria-hidden="true" />
            AI Connect
          </h2>
          <p className="panel-note">{copy.connectDescription}</p>
          <Status>{copy.connectStatus}</Status>
        </Panel>
      </div>

      {summary}

      {gpus.length > 1 && (
        <Panel className="adapter-panel">
          <details>
            <summary>{copy.adapters}</summary>
            <ul className="adapter-list">
              {gpus.map((device, index) => (
                <li key={index}>
                  <strong>{read(device.name)}</strong>
                  <dl className="data-list">
                    <DataRow
                      label={copy.load}
                      value={read(device.usagePercent, percentage)}
                    />
                    <DataRow
                      label={copy.vramUsed}
                      value={read(device.vramUsedBytes, bytes)}
                    />
                    <DataRow
                      label={copy.vramTotal}
                      value={read(device.vramTotalBytes, bytes)}
                    />
                  </dl>
                </li>
              ))}
            </ul>
          </details>
        </Panel>
      )}
    </div>
  );
}
