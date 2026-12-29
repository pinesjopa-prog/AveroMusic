import type { ReactNode } from "react";
import { Music2 } from "lucide-react";

export function TrackTableSkeleton({ rows = 8 }: { rows?: number }) {
  return (
    <div
      className="overflow-hidden border"
      style={{
        borderColor: "var(--av-border)",
        borderRadius: "var(--av-radius-lg)",
        background: "var(--av-bg-elevated)",
      }}
      aria-busy="true"
      aria-label="Загрузка списка треков"
    >
      <div
        className="grid grid-cols-[36px_1fr_200px_56px_40px] items-center border-b px-3 py-1.5 text-[10.5px] font-medium uppercase tracking-wider"
        style={{
          borderColor: "var(--av-border)",
          color: "var(--av-text-subtle)",
        }}
      >
        <span>#</span>
        <span>Название</span>
        <span>Альбом</span>
        <span className="text-right">Время</span>
        <span />
      </div>
      <div>
        {Array.from({ length: rows }).map((_, i) => (
          <div
            key={i}
            className="grid h-[40px] grid-cols-[36px_1fr_200px_56px_40px] items-center border-b px-3 last:border-b-0"
            style={{ borderColor: "var(--av-border)" }}
          >
            <div className="av-skeleton h-3 w-4" />
            <div className="flex items-center gap-2.5 pr-4">
              <div className="av-skeleton h-7 w-7 shrink-0" />
              <div className="min-w-0 flex-1 space-y-1.5">
                <div
                  className="av-skeleton h-2.5"
                  style={{ width: `${45 + ((i * 17) % 35)}%` }}
                />
                <div
                  className="av-skeleton h-2"
                  style={{ width: `${28 + ((i * 13) % 25)}%` }}
                />
              </div>
            </div>
            <div
              className="av-skeleton h-2.5"
              style={{ width: `${55 + ((i * 19) % 30)}%` }}
            />
            <div className="av-skeleton ml-auto h-2.5 w-8" />
            <div className="av-skeleton ml-auto h-4 w-4" />
          </div>
        ))}
      </div>
    </div>
  );
}

export function EmptyState({
  icon,
  title,
  description,
  action,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  action?: ReactNode;
}) {
  return (
    <div
      className="av-surface flex max-w-[520px] flex-col items-start gap-2.5 p-5"
      role="status"
    >
      <div
        className="flex h-8 w-8 items-center justify-center border"
        style={{
          borderColor: "var(--av-border)",
          borderRadius: "var(--av-radius)",
          color: "var(--av-text-muted)",
        }}
      >
        {icon}
      </div>
      <div>
        <div className="text-[13.5px] font-semibold">{title}</div>
        <p
          className="mt-1 text-[12px] leading-relaxed"
          style={{ color: "var(--av-text-muted)", maxWidth: "60ch" }}
        >
          {description}
        </p>
      </div>
      {action && <div className="pt-0.5">{action}</div>}
    </div>
  );
}

export function CoverThumb({
  src,
  alt = "",
  sizeClass = "h-7 w-7",
  iconSizeClass = "h-3.5 w-3.5",
}: {
  src: string | null | undefined;
  alt?: string;
  sizeClass?: string;
  iconSizeClass?: string;
}) {
  if (src) {
    return (
      <img
        src={src}
        alt={alt}
        loading="lazy"
        className={`${sizeClass} aspect-square shrink-0 object-cover`}
        style={{
          borderRadius: "var(--av-radius)",
          background: "var(--av-hover)",
        }}
      />
    );
  }
  return (
    <div
      className={`${sizeClass} flex aspect-square shrink-0 items-center justify-center border`}
      style={{
        borderColor: "var(--av-border)",
        borderRadius: "var(--av-radius)",
        background: "var(--av-bg)",
        color: "var(--av-text-subtle)",
      }}
    >
      <Music2 className={iconSizeClass} />
    </div>
  );
}

export function MediaCard({
  coverUrl,
  title,
  subtitle,
  onClick,
}: {
  coverUrl: string | null | undefined;
  title: string;
  subtitle?: string;
  onClick?: () => void;
}) {
  const interactive = Boolean(onClick);
  const Tag = interactive ? "button" : "div";

  return (
    <Tag
      type={interactive ? "button" : undefined}
      onClick={onClick}
      className={`av-surface group flex flex-col gap-2 p-2.5 text-left transition-colors ${
        interactive ? "cursor-pointer hover:bg-[var(--av-hover)]" : ""
      }`}
    >
      <div
        className="aspect-square w-full overflow-hidden border"
        style={{
          borderColor: "var(--av-border)",
          borderRadius: "var(--av-radius)",
          background: "var(--av-bg)",
        }}
      >
        {coverUrl ? (
          <img
            src={coverUrl}
            alt={title}
            loading="lazy"
            className="h-full w-full object-cover transition-transform duration-200 group-hover:scale-[1.03]"
          />
        ) : (
          <div
            className="flex h-full w-full items-center justify-center"
            style={{ color: "var(--av-text-subtle)" }}
          >
            <Music2 className="h-6 w-6" />
          </div>
        )}
      </div>
      <div className="min-w-0">
        <div className="truncate text-[12px] font-medium leading-snug">
          {title}
        </div>
        {subtitle && (
          <div
            className="mt-0.5 truncate text-[11px] leading-snug tabular-nums"
            style={{ color: "var(--av-text-muted)" }}
          >
            {subtitle}
          </div>
        )}
      </div>
    </Tag>
  );
}
