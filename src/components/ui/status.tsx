type Tone = "success" | "warning" | "danger" | "neutral";

export function Status({
  tone = "neutral",
  children,
}: {
  tone?: Tone;
  children: string;
}) {
  return (
    <span className="status" data-tone={tone} role="status">
      <span className="status-dot" aria-hidden="true" />
      {children}
    </span>
  );
}
