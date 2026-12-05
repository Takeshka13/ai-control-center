import { Activity, LayoutDashboard, Smartphone, Terminal } from "lucide-react";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { intervals, isInterval, isTheme } from "@/state/snapshot";
import { useApplication } from "@/state/use-application";
import { messages } from "./messages";
import { TelemetryPanel } from "./telemetry-panel";

const languageOptions = [
  { locale: "en", label: "English", abbreviation: "EN" },
  { locale: "ru", label: "Русский", abbreviation: "RU" },
] as const;

export function Dashboard() {
  const {
    snapshot,
    connectionError,
    settingsError,
    locale,
    pending,
    changeLocale,
    changeTheme,
    changeInterval,
  } = useApplication();
  const copy = messages[locale];
  const interval = snapshot?.intervalSeconds ?? 2;
  const settingsDisabled = !snapshot?.settingsWritable || pending;
  const status = connectionError
    ? copy.unavailable
    : snapshot
      ? copy.ready
      : copy.connecting;

  return (
    <div className="min-h-screen bg-background text-foreground">
      <header className="border-b border-border bg-card/80">
        <div className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-6 py-4 sm:px-10">
          <div className="flex items-center gap-3 font-semibold">
            <Terminal
              className="size-9 rounded-lg border border-primary/30 bg-primary/10 p-2 text-primary"
              aria-hidden="true"
            />
            AI Control Center
          </div>
          <div
            className="flex rounded-lg border border-border bg-background p-1"
            role="group"
            aria-label={copy.language}
          >
            {languageOptions.map((option) => (
              <Button
                key={option.locale}
                type="button"
                lang={option.locale}
                aria-label={option.label}
                aria-pressed={option.locale === locale}
                className="h-8 px-3 font-mono"
                variant={option.locale === locale ? "default" : "ghost"}
                disabled={!snapshot?.settingsWritable}
                aria-disabled={pending}
                onClick={() => {
                  if (!pending && option.locale !== locale)
                    void changeLocale(option.locale);
                }}
              >
                {option.abbreviation}
              </Button>
            ))}
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-6xl px-6 py-10 sm:px-10 sm:py-14">
        <div className="mb-8 flex flex-wrap items-end justify-between gap-4">
          <div>
            <h1 className="flex items-center gap-3 text-4xl font-semibold tracking-tight sm:text-5xl">
              <LayoutDashboard
                className="size-7 text-primary sm:size-8"
                aria-hidden="true"
              />
              {copy.dashboard}
            </h1>
            <p className="mt-3 text-sm text-muted-foreground" lang="en">
              PowerToys for the AI Era.
            </p>
          </div>
          <p
            role="status"
            className="inline-flex items-center gap-2 rounded-full border border-border bg-card px-3 py-1.5 text-xs font-medium"
          >
            <Activity
              className={cn(
                "size-3.5",
                snapshot && !connectionError
                  ? "text-primary"
                  : "text-muted-foreground",
              )}
              aria-hidden="true"
            />
            {status}
          </p>
        </div>

        {(connectionError ||
          settingsError ||
          snapshot?.settingsWritable === false) && (
          <p
            className="mb-5 rounded-lg border border-red-400/30 bg-red-400/10 p-3 text-sm text-red-200"
            role="alert"
          >
            {connectionError
              ? copy.connectionError
              : settingsError
                ? copy.settingsError
                : copy.readOnlySettings}
          </p>
        )}

        <TelemetryPanel locale={locale} interval={interval} />

        <div className="grid gap-4 md:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
          <section
            aria-labelledby="application-state"
            className="rounded-2xl border border-border bg-card p-6"
          >
            <h2 id="application-state" className="text-xl font-semibold">
              {copy.applicationState}
            </h2>
            <p className="mt-2 text-sm leading-relaxed text-muted-foreground">
              {copy.applicationStateDescription}
            </p>
            <div className="mt-4 flex flex-wrap gap-4">
              <label className="grid gap-1 text-sm">
                {copy.theme}
                <select
                  className="rounded-md border border-border bg-background px-2 py-1.5"
                  value={snapshot?.theme ?? "dark"}
                  disabled={settingsDisabled}
                  onChange={({ currentTarget: { value } }) => {
                    if (isTheme(value)) void changeTheme(value);
                  }}
                >
                  {Object.entries(copy.themes).map(([key, label]) => (
                    <option key={key} value={key}>
                      {label}
                    </option>
                  ))}
                </select>
              </label>
              <label className="grid gap-1 text-sm">
                {copy.refreshInterval}
                <select
                  className="rounded-md border border-border bg-background px-2 py-1.5"
                  value={interval}
                  disabled={settingsDisabled}
                  onChange={({ currentTarget: { value } }) => {
                    const seconds = Number(value);
                    if (isInterval(seconds)) void changeInterval(seconds);
                  }}
                >
                  {intervals.map((seconds) => (
                    <option key={seconds} value={seconds}>
                      {seconds} {copy.seconds}
                    </option>
                  ))}
                </select>
              </label>
            </div>
            <dl className="mt-6 grid grid-cols-3 gap-3 border-t border-border pt-5">
              <div>
                <dt>{copy.eventSchema}</dt>
                <dd>{snapshot?.schemaVersion ?? "—"}</dd>
              </div>
              <div>
                <dt>{copy.revision}</dt>
                <dd>{snapshot?.revision ?? "—"}</dd>
              </div>
              <div>
                <dt>{copy.interface}</dt>
                <dd>{copy.languageName}</dd>
              </div>
            </dl>
          </section>

          <section
            aria-labelledby="ai-connect"
            className="rounded-2xl border border-border bg-card p-6"
          >
            <Smartphone className="size-6 text-primary" aria-hidden="true" />
            <h2 id="ai-connect" className="mt-4 text-xl font-semibold">
              AI Connect
            </h2>
            <p className="mt-2 text-sm leading-relaxed text-muted-foreground">
              {copy.connectDescription}
            </p>
            <p className="mt-5 text-xs font-medium text-muted-foreground">
              {copy.connectStatus}
            </p>
          </section>
        </div>
      </main>
    </div>
  );
}
