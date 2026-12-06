import { invoke } from "@tauri-apps/api/core";
import { Radio, ShieldAlert, Smartphone } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Panel } from "@/components/ui/panel";
import { Status } from "@/components/ui/status";
import type { Locale } from "@/state/snapshot";

type Network = { name: string; ip: string; loopback: boolean };
type Device = {
  id: string;
  pairedAt: number;
  lastSeenAt: number;
  connected: boolean;
};
type Pending = { id: string; verification: string; requestedAt: number };
type ConnectStatus = {
  running: boolean;
  address: string | null;
  port: number | null;
  preferredIp: string | null;
  preferredPort: number;
  inviteAvailable: boolean;
  pending: Pending[];
  devices: Device[];
  activeSessions: number;
  storageAvailable: boolean;
};
type Pairing = { qr: string; link: string; expiresAt: number };
const copy = {
  en: {
    on: "Server on",
    off: "Server off",
    unknown: "Status unavailable",
    open: "Open AI Connect",
    detail:
      "View PC metrics and AI activity on a phone on the same local network.",
    server: "LAN server",
    interface: "Network interface",
    choose: "Choose an interface",
    port: "Port",
    auto: "Enter 0 for an available port",
    check: "Refresh network interfaces",
    loopback: "this PC only",
    consent: "I agree to experimental, unencrypted HTTP on a trusted network.",
    warning:
      "Someone on the network may read or alter traffic or steal a session. Monitoring is read-only. Project names, prompts, and secrets are excluded.",
    start: "Start server",
    stop: "Stop server",
    pair: "Pair device",
    copy: "Copy link",
    copied: "Link copied",
    scan: "Scan the QR code with the phone camera. Match the six-digit number before approving.",
    expiration: "Link expires at",
    approvals: "Pairing requests",
    approve: "Approve",
    decline: "Decline",
    devices: "Devices",
    empty: "No connected devices",
    live: "Streaming",
    dormant: "Not streaming",
    lastSeen: "Last activity",
    revoke: "Revoke access",
    revokeAll: "Revoke access for all devices",
    revokeAllPrompt:
      "All devices will need to pair again. Revoke their access?",
    confirmRevokeAll: "Confirm revocation",
    cancel: "Cancel",
    diagnostics: "Connection diagnostics",
    networkHelp:
      "Connect both devices to the same Wi-Fi and select the interface for that network. If the address does not load, check network isolation and Windows Firewall for this app.",
    storage: "Device storage is unavailable.",
    error: "AI Connect could not complete the action.",
    portBusy: "The port is in use. Choose another port or enter 0.",
    bind: "Could not listen on the selected interface and port.",
    interfaces: "The selected interface is unavailable. Refresh the list.",
    expired: "This pairing request has expired.",
    assets:
      "The mobile build is missing. Run npm run build:mobile and rebuild the desktop app.",
  },
  ru: {
    on: "Сервер включён",
    off: "Сервер выключен",
    unknown: "Статус недоступен",
    open: "Открыть AI Connect",
    detail:
      "Смотрите показатели ПК и активность ИИ на телефоне в той же локальной сети.",
    server: "LAN-сервер",
    interface: "Сетевой интерфейс",
    choose: "Выберите интерфейс",
    port: "Порт",
    auto: "0 — выбрать свободный порт автоматически",
    check: "Обновить список интерфейсов",
    loopback: "только этот ПК",
    consent:
      "Я согласен на экспериментальный режим без шифрования HTTP в доверенной сети.",
    warning:
      "Участник сети может прочитать или изменить трафик либо перехватить сессию. Доступ только для мониторинга. Имена проектов, промпты и секреты исключены.",
    start: "Запустить сервер",
    stop: "Остановить сервер",
    pair: "Подключить устройство",
    copy: "Скопировать ссылку",
    copied: "Ссылка скопирована",
    scan: "Отсканируйте QR-код камерой телефона. Сверьте шестизначный номер перед подтверждением.",
    expiration: "Ссылка действует до",
    approvals: "Запросы на сопряжение",
    approve: "Подтвердить",
    decline: "Отклонить",
    devices: "Устройства",
    empty: "Нет подключённых устройств",
    live: "Получает данные",
    dormant: "Нет потока",
    lastSeen: "Последняя активность",
    revoke: "Отозвать доступ",
    revokeAll: "Отозвать доступ у всех устройств",
    revokeAllPrompt:
      "Всем устройствам потребуется новое сопряжение. Отозвать доступ?",
    confirmRevokeAll: "Подтвердить отзыв",
    cancel: "Отмена",
    diagnostics: "Диагностика подключения",
    networkHelp:
      "Подключите оба устройства к одной сети Wi-Fi и выберите её интерфейс. Если адрес не открывается, проверьте изоляцию устройств в сети и правила брандмауэра Windows для приложения.",
    storage: "Хранилище устройств недоступно.",
    error: "AI Connect не удалось выполнить действие.",
    portBusy: "Порт занят. Выберите другой или введите 0.",
    bind: "Не удалось открыть выбранный интерфейс и порт.",
    interfaces: "Выбранный интерфейс недоступен. Обновите список.",
    expired: "Запрос на сопряжение истёк.",
    assets:
      "Мобильная сборка отсутствует. Выполните npm run build:mobile и пересоберите приложение.",
  },
};

export function useConnect() {
  const [status, setStatus] = useState<ConnectStatus>();
  const sequence = useRef(0);
  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    async function read() {
      const request = ++sequence.current;
      try {
        const next = await invoke<ConnectStatus>("get_connect");
        if (active && request === sequence.current) setStatus(next);
      } catch {
        if (active && request === sequence.current) setStatus(undefined);
      }
      if (active && status?.running) timer = setTimeout(read, 1000);
    }
    void read();
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [status?.running]);
  return {
    status,
    async command<T>(name: string, args?: Record<string, unknown>) {
      const result = await invoke<T>(name, args);
      const request = ++sequence.current;
      const next = await invoke<ConnectStatus>("get_connect");
      if (request === sequence.current) setStatus(next);
      return result;
    },
  };
}

export function ConnectSummary({
  locale,
  status,
}: {
  locale: Locale;
  status?: ConnectStatus;
}) {
  const c = copy[locale];
  return (
    <div className="grid gap-2">
      <p className="panel-note">{c.detail}</p>
      <div className="flex flex-wrap items-center gap-3">
        <Status tone={status?.running ? "success" : "neutral"}>
          {status?.running
            ? `${c.on} · ${status.devices.filter((device) => device.connected).length}`
            : status
              ? c.off
              : c.unknown}
        </Status>
        <Button asChild variant="ghost" className="px-2 py-1">
          <a href="#/connect">{c.open}</a>
        </Button>
      </div>
    </div>
  );
}

export function ConnectPage({
  locale,
  connect,
}: {
  locale: Locale;
  connect: ReturnType<typeof useConnect>;
}) {
  const c = copy[locale];
  const { status, command } = connect;
  const [networks, setNetworks] = useState<Network[]>([]);
  const [choice, setChoice] = useState<string>();
  const [portChoice, setPort] = useState<string>();
  const [consent, setConsent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [confirmAll, setConfirmAll] = useState(false);
  const [error, setError] = useState<string>();
  const [pairing, setPairing] = useState<Pairing>();
  const [copied, setCopied] = useState(false);
  const port = portChoice ?? String(status?.preferredPort ?? 45827);
  const ip =
    choice ??
    networks.find((item) => item.ip === status?.preferredIp)?.ip ??
    "";
  const date = new Intl.DateTimeFormat(locale, {
    dateStyle: "short",
    timeStyle: "medium",
  });
  const field =
    "w-full rounded-md border border-[var(--ds-control-border)] bg-background px-2 py-2";
  const button = "px-3 py-2";
  const visiblePair =
    status?.running && status.inviteAvailable ? pairing : undefined;

  useEffect(() => {
    let active = true;
    void invoke<Network[]>("connect_interfaces").then(
      (items) => {
        if (active) setNetworks(items);
      },
      () => {
        if (active) setError("interfaces");
      },
    );
    return () => {
      active = false;
    };
  }, []);

  async function act(work: () => Promise<unknown>) {
    setBusy(true);
    setError(undefined);
    try {
      await work();
    } catch (error) {
      setError(typeof error === "string" ? error : "error");
    } finally {
      setBusy(false);
    }
  }
  function errorMessage() {
    switch (error) {
      case "port_busy":
        return c.portBusy;
      case "bind":
        return c.bind;
      case "interfaces":
        return c.interfaces;
      case "expired":
        return c.expired;
      case "assets":
        return c.assets;
      default:
        return c.error;
    }
  }

  return (
    <div className="grid gap-3">
      <Panel className="grid gap-3">
        <h2 className="panel-title">
          <Radio size={17} />
          {c.server}
        </h2>
        <p className="panel-note">{c.detail}</p>
        <div className="flex flex-wrap gap-3 items-center">
          <Status tone={status?.running ? "success" : "neutral"}>
            {status?.running ? c.on : status ? c.off : c.unknown}
          </Status>
          {status?.address && (
            <>
              <code className="break-all">{status.address}</code>
              {status.port === 80 && <span>{c.port} 80</span>}
            </>
          )}
        </div>
        <div className="rounded-md border border-border bg-background p-3 text-muted-foreground">
          <ShieldAlert
            className="mr-2 inline align-text-bottom"
            size={16}
            aria-hidden="true"
          />
          {c.warning}
        </div>
        {status?.running ? (
          <div className="flex flex-wrap gap-2">
            <Button
              className={button}
              disabled={busy}
              onClick={() =>
                void act(async () => {
                  setPairing(await command<Pairing>("create_pairing"));
                  setCopied(false);
                })
              }
            >
              {c.pair}
            </Button>
            <Button
              className={button}
              variant="ghost"
              disabled={busy}
              onClick={() =>
                void act(async () => {
                  await command("stop_connect");
                  setPairing(undefined);
                  setConsent(false);
                })
              }
            >
              {c.stop}
            </Button>
          </div>
        ) : (
          <form
            className="grid gap-3"
            onSubmit={(event) => {
              event.preventDefault();
              void act(() =>
                command("start_connect", { ip, port: Number(port), consent }),
              );
            }}
          >
            <div className="grid gap-3 min-[650px]:grid-cols-2">
              <label>
                {c.interface}
                <select
                  className={field}
                  required
                  value={ip}
                  onChange={(event) => setChoice(event.currentTarget.value)}
                >
                  <option value="">{c.choose}</option>
                  {networks.map((item) => (
                    <option key={item.ip} value={item.ip}>
                      {item.name} · {item.ip}
                      {item.loopback ? ` (${c.loopback})` : ""}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                {c.port}
                <input
                  className={field}
                  type="number"
                  min="0"
                  max="65535"
                  step="1"
                  required
                  value={port}
                  onChange={(event) => setPort(event.currentTarget.value)}
                />
                <small>{c.auto}</small>
              </label>
            </div>
            <label className="flex gap-2 items-start">
              <input
                type="checkbox"
                className="mt-1 accent-[var(--ds-accent-ink)]"
                checked={consent}
                onChange={(event) => setConsent(event.currentTarget.checked)}
              />
              {c.consent}
            </label>
            <div className="flex flex-wrap gap-2">
              <Button
                className={button}
                type="submit"
                disabled={busy || !status?.storageAvailable || !ip || !consent}
              >
                {c.start}
              </Button>
              <Button
                className={button}
                variant="ghost"
                type="button"
                disabled={busy}
                onClick={() =>
                  void act(async () =>
                    setNetworks(await invoke<Network[]>("connect_interfaces")),
                  )
                }
              >
                {c.check}
              </Button>
            </div>
          </form>
        )}
        {status && !status.storageAvailable && <p role="alert">{c.storage}</p>}
        {error && (
          <p role="alert" className="text-[var(--ds-danger)]">
            {errorMessage()}
          </p>
        )}
      </Panel>
      {visiblePair && (
        <Panel className="grid gap-3">
          <h2 className="panel-title">
            <Smartphone size={17} />
            {c.pair}
          </h2>
          <p>{c.scan}</p>
          <img
            width={192}
            height={192}
            className="max-w-full rounded-md"
            src={visiblePair.qr}
            alt={c.pair}
          />
          <p>
            {c.expiration} {date.format(visiblePair.expiresAt)}
          </p>
          <div>
            <Button
              className={button}
              variant="ghost"
              onClick={() =>
                void act(async () => {
                  await navigator.clipboard.writeText(visiblePair.link);
                  setCopied(true);
                })
              }
            >
              {copied ? c.copied : c.copy}
            </Button>
          </div>
        </Panel>
      )}
      {status && status.pending.length > 0 && (
        <Panel className="grid gap-2">
          <h2 className="panel-title">{c.approvals}</h2>
          <ul className="grid gap-2">
            {status.pending.map((item) => (
              <li className="flex flex-wrap items-center gap-2" key={item.id}>
                <strong className="font-mono tracking-widest">
                  {item.verification}
                </strong>
                <Button
                  className={button}
                  disabled={busy}
                  onClick={() =>
                    void act(() =>
                      command("decide_pairing", { id: item.id, approve: true }),
                    )
                  }
                >
                  {c.approve}
                </Button>
                <Button
                  className={button}
                  variant="ghost"
                  disabled={busy}
                  onClick={() =>
                    void act(() =>
                      command("decide_pairing", {
                        id: item.id,
                        approve: false,
                      }),
                    )
                  }
                >
                  {c.decline}
                </Button>
              </li>
            ))}
          </ul>
        </Panel>
      )}
      <Panel className="grid gap-3">
        <h2 className="panel-title">{c.devices}</h2>
        {status?.devices.length ? (
          <ul className="grid gap-2">
            {status.devices.map((item) => (
              <li
                className="flex flex-wrap items-center gap-3 border-b border-border pb-2"
                key={item.id}
              >
                <code>#{item.id.slice(0, 8)}</code>
                <Status tone={item.connected ? "success" : "neutral"}>
                  {item.connected ? c.live : c.dormant}
                </Status>
                <span className="text-muted-foreground">
                  {c.lastSeen} {date.format(item.lastSeenAt)}
                </span>
                <Button
                  className={button}
                  variant="ghost"
                  disabled={busy}
                  onClick={() =>
                    void act(() => command("revoke_connect", { id: item.id }))
                  }
                >
                  {c.revoke}
                </Button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="panel-note">{c.empty}</p>
        )}
        {Boolean(
          status?.devices.length ||
          status?.pending.length ||
          status?.inviteAvailable,
        ) &&
          (confirmAll ? (
            <div className="grid gap-2">
              <p role="status">{c.revokeAllPrompt}</p>
              <div className="flex flex-wrap gap-2">
                <Button
                  className={button}
                  disabled={busy}
                  onClick={() =>
                    void act(async () => {
                      await command("revoke_connect", { id: null });
                      setPairing(undefined);
                      setConfirmAll(false);
                    })
                  }
                >
                  {c.confirmRevokeAll}
                </Button>
                <Button
                  className={button}
                  variant="ghost"
                  disabled={busy}
                  onClick={() => setConfirmAll(false)}
                >
                  {c.cancel}
                </Button>
              </div>
            </div>
          ) : (
            <div>
              <Button
                className={button}
                variant="ghost"
                disabled={busy}
                onClick={() => setConfirmAll(true)}
              >
                {c.revokeAll}
              </Button>
            </div>
          ))}
      </Panel>
      <Panel>
        <h2 className="panel-title">{c.diagnostics}</h2>
        <p className="panel-note">{c.networkHelp}</p>
      </Panel>
    </div>
  );
}
