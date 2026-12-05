import { Languages, Monitor, Timer } from "lucide-react";
import { Panel } from "@/components/ui/panel";
import { messages } from "@/modules/dashboard/messages";
import { intervals, isInterval, isTheme } from "@/state/snapshot";
import type { useApplication } from "@/state/use-application";

export function Settings({
  application,
}: {
  application: ReturnType<typeof useApplication>;
}) {
  const {
    snapshot,
    connectionError,
    settingsError,
    pending,
    locale,
    changeLocale,
    changeTheme,
    changeInterval,
  } = application;
  const copy = messages[locale];
  const disabled = !snapshot?.settingsWritable || pending;
  const notice = connectionError
    ? copy.connectionError
    : settingsError
      ? copy.settingsError
      : snapshot?.settingsWritable === false
        ? copy.readOnlySettings
        : null;

  return (
    <div className="settings-page">
      {notice && (
        <p className="settings-notice" role="alert">
          {notice}
        </p>
      )}
      <Panel className="settings-panel" aria-label={copy.preferences}>
        <label className="setting">
          <span className="setting-icon">
            <Languages size={18} aria-hidden="true" />
          </span>
          <span className="setting-copy">
            <strong>{copy.language}</strong>
          </span>
          <select
            value={locale}
            disabled={disabled}
            onChange={({ currentTarget: { value } }) => {
              if (value === "en" || value === "ru") void changeLocale(value);
            }}
          >
            <option value="en" lang="en">
              English
            </option>
            <option value="ru" lang="ru">
              Русский
            </option>
          </select>
        </label>
        <label className="setting">
          <span className="setting-icon">
            <Monitor size={18} aria-hidden="true" />
          </span>
          <span className="setting-copy">
            <strong>{copy.theme}</strong>
            <small>{copy.themeHint}</small>
          </span>
          <select
            value={snapshot?.theme ?? "dark"}
            disabled={disabled}
            onChange={({ currentTarget: { value } }) => {
              if (isTheme(value)) void changeTheme(value);
            }}
          >
            {Object.entries(copy.themes).map(([theme, label]) => (
              <option key={theme} value={theme}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label className="setting">
          <span className="setting-icon">
            <Timer size={18} aria-hidden="true" />
          </span>
          <span className="setting-copy">
            <strong>{copy.refreshInterval}</strong>
            <small>{copy.intervalHint}</small>
          </span>
          <select
            value={snapshot?.intervalSeconds ?? 2}
            disabled={disabled}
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
      </Panel>
    </div>
  );
}
