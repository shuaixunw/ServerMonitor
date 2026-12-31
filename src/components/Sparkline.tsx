import React, { useId } from "react";

interface SparklineProps {
  values: number[];
  secondaryValues?: number[];
  maxVal?: number;
  color: string;
  secondaryColor?: string;
  width?: number;
  height?: number;
  fill?: boolean;
}

export const Sparkline: React.FC<SparklineProps> = ({
  values,
  secondaryValues,
  maxVal,
  color,
  secondaryColor,
  width = 88,
  height = 24,
  fill = true,
}) => {
  const gradId = useId().replace(/:/g, "");

  if (values.length < 2) {
    return (
      <svg
        width={width}
        height={height}
        viewBox={`0 0 ${width} ${height}`}
        className="sparkline-svg"
        aria-hidden="true"
      >
        <line
          x1={0}
          y1={height - 2}
          x2={width}
          y2={height - 2}
          stroke="rgba(148,163,184,0.22)"
          strokeWidth={1.2}
          strokeDasharray="2 3"
        />
      </svg>
    );
  }

  const allVals = secondaryValues ? [...values, ...secondaryValues] : values;
  const computedMax =
    maxVal ?? Math.max(1, ...allVals.filter((v) => Number.isFinite(v)));

  const buildPath = (series: number[]) => {
    const padY = 2;
    const usableH = height - padY * 2;
    const stepX = width / Math.max(1, series.length - 1);
    return series
      .map((v, i) => {
        const clamped = Math.max(0, Math.min(computedMax, v || 0));
        const x = +(i * stepX).toFixed(1);
        const y = +(height - padY - (clamped / computedMax) * usableH).toFixed(1);
        return `${i === 0 ? "M" : "L"}${x},${y}`;
      })
      .join(" ");
  };

  const linePath = buildPath(values);
  const areaPath = `${linePath} L${width},${height} L0,${height} Z`;
  const secondaryPath =
    secondaryValues && secondaryValues.length >= 2
      ? buildPath(secondaryValues)
      : null;

  return (
    <svg
      width={width}
      height={height}
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      className="sparkline-svg"
      aria-hidden="true"
    >
      {fill && (
        <defs>
          <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity="0.32" />
            <stop offset="100%" stopColor={color} stopOpacity="0.02" />
          </linearGradient>
        </defs>
      )}
      {fill && <path d={areaPath} fill={`url(#${gradId})`} />}
      <path
        d={linePath}
        fill="none"
        stroke={color}
        strokeWidth={1.6}
        strokeLinejoin="round"
        strokeLinecap="round"
      />
      {secondaryPath && secondaryColor && (
        <path
          d={secondaryPath}
          fill="none"
          stroke={secondaryColor}
          strokeWidth={1.5}
          strokeLinejoin="round"
          strokeLinecap="round"
          strokeDasharray="3 2"
        />
      )}
    </svg>
  );
};
