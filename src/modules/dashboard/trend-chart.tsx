import { useEffect, useRef } from "react";
import { Panel } from "@/components/ui/panel";
import {
  chartSegments,
  type History,
  type Series,
} from "@/state/telemetry-history";
import type { Locale } from "@/state/snapshot";
import { messages } from "./messages";

export function TrendChart({
  history,
  series,
  locale,
  value,
}: {
  history: History;
  series: Series;
  locale: Locale;
  value: string;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const copy = messages[locale];
  const title = series === "cpu" ? copy.cpuTrend : copy.ramTrend;
  const hasData = history.some((point) => point[series] !== null);

  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext("2d");
    if (!element || !context) return;
    const segments = chartSegments(history, series);

    function draw() {
      if (!element || !context) return;
      const { width, height } = element.getBoundingClientRect();
      if (!width || !height) return;
      const deviceScale = window.devicePixelRatio || 1;
      const pixelWidth = Math.round(width * deviceScale);
      const pixelHeight = Math.round(height * deviceScale);
      if (element.width !== pixelWidth) element.width = pixelWidth;
      if (element.height !== pixelHeight) element.height = pixelHeight;
      context.setTransform(
        pixelWidth / width,
        0,
        0,
        pixelHeight / height,
        0,
        0,
      );
      context.clearRect(0, 0, width, height);

      const style = getComputedStyle(element);
      const line = style.getPropertyValue("--chart-line").trim();
      const fill = style.getPropertyValue("--chart-fill").trim();
      const left = 2;
      const right = width - 3;
      const top = 5;
      const bottom = height - 5;
      const y = (percent: number) => bottom - (percent / 100) * (bottom - top);
      const x = (fraction: number) => left + fraction * (right - left);
      context.strokeStyle = style.getPropertyValue("--ds-border").trim();
      context.lineWidth = 1;
      context.beginPath();
      for (const level of [0, 50, 100]) {
        context.moveTo(left, y(level));
        context.lineTo(right, y(level));
      }
      context.stroke();

      context.lineJoin = "round";
      context.lineCap = "round";
      for (const segment of segments) {
        const first = segment[0]!;
        const last = segment.at(-1)!;
        if (segment.length > 1) {
          context.beginPath();
          context.moveTo(x(first.x), bottom);
          for (const point of segment)
            context.lineTo(x(point.x), y(point.percent));
          context.lineTo(x(last.x), bottom);
          context.closePath();
          context.fillStyle = fill;
          context.fill();
          context.beginPath();
          context.moveTo(x(first.x), y(first.percent));
          for (const point of segment.slice(1))
            context.lineTo(x(point.x), y(point.percent));
          context.strokeStyle = line;
          context.lineWidth = 2;
          context.stroke();
        }
        context.beginPath();
        context.arc(x(last.x), y(last.percent), 2.5, 0, 2 * Math.PI);
        context.fillStyle = line;
        context.fill();
      }
    }

    draw();
    const resize = new ResizeObserver(draw);
    resize.observe(element);
    const theme = new MutationObserver(draw);
    theme.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    return () => {
      resize.disconnect();
      theme.disconnect();
    };
  }, [history, series]);

  return (
    <Panel
      className="trend"
      data-series={series}
      aria-labelledby={`${series}-trend`}
    >
      <header className="trend-header">
        <div>
          <h2 id={`${series}-trend`}>{title}</h2>
          <p>{copy.lastMinute}</p>
        </div>
        <strong className="trend-value">{value}</strong>
      </header>
      <div className="trend-plot">
        <div className="axis axis-y" aria-hidden="true">
          <span>100%</span>
          <span>50%</span>
          <span>0%</span>
        </div>
        <div className="trend-figure">
          <canvas
            ref={canvas}
            role="img"
            aria-label={`${title}, ${copy.lastMinute}, ${hasData ? value : copy.noReadings}`}
          />
          {!hasData && <p className="trend-empty">{copy.noReadings}</p>}
        </div>
        <div className="axis axis-x" aria-hidden="true">
          <span>−60 {copy.seconds}</span>
          <span>−30 {copy.seconds}</span>
          <span>{copy.now}</span>
        </div>
      </div>
    </Panel>
  );
}
