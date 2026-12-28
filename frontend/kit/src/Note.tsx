import { CircleAlert, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";

const tones = {
  /** Something stands in the way. */
  error: { box: "border-danger/45 bg-danger/10", icon: "text-danger", Icon: CircleAlert },
  /** Something to think of before going on. */
  warning: {
    box: "border-accent-ink/45 bg-accent-tint",
    icon: "text-accent-ink",
    Icon: TriangleAlert,
  },
};

interface NoteProps {
  children: ReactNode;
  /** Given on a light surface. Left out, it is the quiet remark of a dark one. */
  tone?: keyof typeof tones;
}

/**
 * A remark that lies where it is, and is not read out as it appears. Without a
 * tone, for a dark surface: what to know, with nothing gone wrong. With one, for
 * a light surface.
 */
export function Note({ children, tone }: NoteProps) {
  if (!tone) {
    // Nothing to use, so it lies flat. Over an image the hero lies under it, as
    // under the glass
    return (
      <p className="rounded-box border border-on-hero/16 bg-(--theme-glass-under) px-4 py-3 text-sm">
        {children}
      </p>
    );
  }
  const { box, icon, Icon } = tones[tone];
  return (
    <p data-tone={tone} className={`flex gap-2.5 rounded-box border px-4 py-3 text-text ${box}`}>
      <Icon aria-hidden size={18} className={`mt-0.75 shrink-0 ${icon}`} />
      <span className="min-w-0 break-words">{children}</span>
    </p>
  );
}

/**
 * A part of a panel set apart from the rest, such as one of two actions that
 * must not be taken for each other. On a light surface.
 */
export function Box({ children, tinted = false }: { children: ReactNode; tinted?: boolean }) {
  const look = tinted ? "border-transparent bg-primary-tint" : "border-border";
  return (
    <div className={`flex flex-col items-start gap-3 rounded-box border ${look} p-4`}>
      {children}
    </div>
  );
}
