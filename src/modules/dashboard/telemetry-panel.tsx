import { type ReactNode } from "react";
import { type Locale } from "@/state/snapshot";
import { type Metric } from "@/state/telemetry";
import { useTelemetry } from "@/state/use-telemetry";
import { messages } from "./messages";

const card = "min-w-0 rounded-2xl border border-border bg-card p-5";
const formatters = {
  en: {
    number: new Intl.NumberFormat("en", { maximumFractionDigits: 1 }),
    percent: new Intl.NumberFormat("en", {
      style: "percent",
      maximumFractionDigits: 1,
    }),
    time: new Intl.DateTimeFormat("en", { timeStyle: "medium" }),
  },
  ru: {
    number: new Intl.NumberFormat("ru", { maximumFractionDigits: 1 }),
    percent: new Intl.NumberFormat("ru", {
      style: "percent",
      maximumFractionDigits: 1,
    }),
    time: new Intl.DateTimeFormat("ru", { timeStyle: "medium" }),
  },
};

function Reading({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-baseline justify-between gap-3">
      <dt>{label}</dt>
      <dd className="mt-0! text-right text-sm!">{children}</dd>
    </div>
  );
}

export function TelemetryPanel({
  locale,
  interval,
}: {
  locale: Locale;
  interval: number;
}) {
  const { sample, status } = useTelemetry(interval);
  const copy = messages[locale];
  const format = formatters[locale];

  function read<T>(
    metric: Metric<T> | undefined,
    show: (value: T) => string = String,
  ) {
    return metric?.status === "available" ? show(metric.value) : copy.missing;
  }

  function bytes(value: number) {
    const gibibyte = 1024 ** 3;
    return value >= gibibyte
      ? `${format.number.format(value / gibibyte)} ${copy.gib}`
      : `${format.number.format(value / 1024 ** 2)} ${copy.mib}`;
  }

  function uptime(seconds: number) {
    const days = Math.floor(seconds / 86400);
    const hours = Math.floor((seconds % 86400) / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    return days
      ? `${days} ${copy.day} ${hours} ${copy.hour} ${minutes} ${copy.minute}`
      : `${hours} ${copy.hour} ${minutes} ${copy.minute}`;
  }

  const percentage = (value: number) => format.percent.format(value / 100);
  const gpus = sample?.gpus;
  const disks = sample?.disks;
  const updated = sample?.measuredAtUnixMs;

  return (
    <section aria-labelledby="telemetry-title" className="mb-4">
      <div className="mb-4 flex flex-wrap items-baseline justify-between gap-2">
        <h2 id="telemetry-title" className="text-xl font-semibold">
          {copy.telemetry}
        </h2>
        <div className="flex flex-wrap gap-3 text-xs text-muted-foreground">
          <span role="status">{copy.telemetryStatus[status]}</span>
          {updated?.status === "available" && (
            <span>
              {copy.measuredAt}{" "}
              <time dateTime={new Date(updated.value).toISOString()}>
                {format.time.format(updated.value)}
              </time>
            </span>
          )}
        </div>
      </div>

      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
        <article className={card}>
          <h3 className="font-semibold">{copy.cpu}</h3>
          <p className="mt-2 text-sm text-muted-foreground break-words">
            {read(sample?.cpu.model)}
          </p>
          <dl className="mt-4 space-y-2">
            <Reading label={copy.load}>
              {read(sample?.cpu.usagePercent, percentage)}
            </Reading>
            <Reading label={copy.physical}>
              {read(sample?.cpu.physicalCores)}
            </Reading>
            <Reading label={copy.logical}>
              {read(sample?.cpu.logicalCores)}
            </Reading>
          </dl>
        </article>
        <article className={card}>
          <h3 className="font-semibold">{copy.ram}</h3>
          <dl className="mt-4 space-y-2">
            <Reading label={copy.used}>
              {read(sample?.memory.usedBytes, bytes)}
            </Reading>
            <Reading label={copy.available}>
              {read(sample?.memory.availableBytes, bytes)}
            </Reading>
            <Reading label={copy.total}>
              {read(sample?.memory.totalBytes, bytes)}
            </Reading>
          </dl>
        </article>
        <article className={card}>
          <h3 className="font-semibold">{copy.gpu}</h3>
          {gpus?.status !== "available" ? (
            <p className="mt-2 text-sm text-muted-foreground">{copy.missing}</p>
          ) : !gpus.value.length ? (
            <p className="mt-2 text-sm text-muted-foreground">{copy.noGpus}</p>
          ) : (
            <ul className="mt-2 space-y-3">
              {gpus.value.map((gpu, index) => (
                <li key={index}>
                  <p className="break-words text-sm text-muted-foreground">
                    {read(gpu.name)}
                  </p>
                  <dl className="mt-3 space-y-2">
                    <Reading label={copy.load}>
                      {read(gpu.usagePercent, percentage)}
                    </Reading>
                    <Reading label={copy.vramTotal}>
                      {read(gpu.vramTotalBytes, bytes)}
                    </Reading>
                    <Reading label={copy.vramUsed}>
                      {read(gpu.vramUsedBytes, bytes)}
                    </Reading>
                  </dl>
                </li>
              ))}
            </ul>
          )}
        </article>
        <article className={card}>
          <h3 className="font-semibold">{copy.system}</h3>
          <dl className="mt-4 space-y-2">
            <Reading label={copy.os}>{read(sample?.system.osVersion)}</Reading>
            <Reading label={copy.hostname}>
              {read(sample?.system.hostname)}
            </Reading>
            <Reading label={copy.uptime}>
              {read(sample?.system.uptimeSeconds, uptime)}
            </Reading>
            <Reading label={copy.processes}>
              {read(sample?.processes, (items) =>
                format.number.format(items.length),
              )}
            </Reading>
          </dl>
        </article>
        <article className={`${card} xl:col-span-2`}>
          <h3 className="font-semibold">{copy.disks}</h3>
          {disks?.status === "available" ? (
            <div className="mt-3 overflow-x-auto">
              <table className="w-full text-sm">
                <thead className="text-xs text-muted-foreground">
                  <tr>
                    <th scope="col" className="text-left">
                      {copy.disk}
                    </th>
                    <th scope="col" className="text-right">
                      {copy.available}
                    </th>
                    <th scope="col" className="text-right">
                      {copy.total}
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {disks.value.map((disk) => (
                    <tr
                      key={disk.mountPoint}
                      className="border-t border-border"
                    >
                      <th
                        scope="row"
                        className="py-2 text-left font-mono font-normal"
                      >
                        {disk.mountPoint}
                      </th>
                      <td className="py-2 text-right tabular-nums">
                        {read(disk.availableBytes, bytes)}
                      </td>
                      <td className="py-2 text-right tabular-nums">
                        {read(disk.totalBytes, bytes)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : (
            <p className="mt-2 text-sm text-muted-foreground">{copy.missing}</p>
          )}
        </article>
      </div>
    </section>
  );
}
