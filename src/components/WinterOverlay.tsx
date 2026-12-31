const FLAKES = Array.from({ length: 32 }, (_, i) => {
  const left = ((i * 31.7 + 7) % 98) + 1;
  const size = 2 + (i % 3);
  const opacity = 0.18 + ((i * 13) % 38) / 100;
  const duration = 11 + ((i * 7) % 12);
  const delay = -((i * 3.1) % duration);
  const drift = (i % 2 === 0 ? 1 : -1) * (10 + (i % 14));
  return { left, size, opacity, duration, delay, drift };
});

const BULB_COLORS = ["#fbbf24", "#7dd3fc", "#fb7185", "#34d399"];

const BULBS = Array.from({ length: 18 }, (_, i) => ({
  color: BULB_COLORS[i % BULB_COLORS.length],
  delay: (i * 0.45) % 3.2,
  duration: 2.6 + (i % 4) * 0.5,
}));

export function SnowfallOverlay() {
  return (
    <div
      className="pointer-events-none fixed inset-0 z-40 overflow-hidden"
      aria-hidden="true"
    >
      {FLAKES.map((f, i) => (
        <span
          key={i}
          className="av-snowflake"
          style={
            {
              left: `${f.left}%`,
              width: `${f.size}px`,
              height: `${f.size}px`,
              opacity: f.opacity,
              animationDuration: `${f.duration}s`,
              animationDelay: `${f.delay}s`,
              "--snow-drift": `${f.drift}px`,
            } as React.CSSProperties
          }
        />
      ))}
    </div>
  );
}

export function TitlebarGarland() {
  return (
    <div
      className="pointer-events-none absolute right-0 bottom-0 left-0 flex items-center justify-around px-6"
      aria-hidden="true"
      style={{ transform: "translateY(2.5px)" }}
    >
      {BULBS.map((b, i) => (
        <span
          key={i}
          className="av-garland-bulb"
          style={{
            background: b.color,
            boxShadow: `0 0 6px ${b.color}`,
            animationDelay: `${b.delay}s`,
            animationDuration: `${b.duration}s`,
          }}
        />
      ))}
    </div>
  );
}
