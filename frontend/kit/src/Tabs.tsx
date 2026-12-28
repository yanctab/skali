import { useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";

export interface Tab {
  id: string;
  label: string;
  content: ReactNode;
  /**
   * Draws a dot after the label, and is what screen readers hear for it, such
   * as "something is missing".
   */
  marked?: string;
}

export interface TabsProps {
  /** What the tabs choose between, read out by screen readers. */
  label: string;
  /** At least one; the first is selected to begin with. */
  tabs: Tab[];
  /** The surface it is on: `dark` for the hero. */
  on?: keyof typeof looks;
  /** The id of the selected tab, where the page chooses it too; give `onSelect` with it. */
  selected?: string;
  /** A tab was picked. */
  onSelect?: (id: string) => void;
}

// The line under the row is a shadow, so that the selected tab's lies over it
// in a row that scrolls. A tab is `relative` so that the hidden words of its
// mark are placed in it, inside the row: otherwise, out at the row's far end,
// they widen the page on a phone
const looks = {
  light: {
    row: "shadow-[inset_0_-1px_0_var(--theme-border)]",
    selected: "border-primary text-text",
    other: "border-transparent text-muted hover:text-text",
    dot: "bg-accent-ink",
  },
  dark: {
    row: "shadow-[inset_0_-1px_0_color-mix(in_srgb,var(--theme-on-hero)_22%,transparent)]",
    selected: "border-accent text-on-hero",
    other: "border-transparent text-on-hero/74 hover:text-on-hero",
    dot: "bg-accent-on-dark",
  },
};

/**
 * One of several views, picked in a row above it. The arrow keys, Home and End
 * move between the tabs, and the Tab key goes on into the view. A view that is
 * not shown keeps what was typed in it.
 */
export function Tabs(props: TabsProps) {
  const { row, views } = useTabs(props);
  return (
    <div className="flex flex-col gap-4">
      {row}
      {views}
    </div>
  );
}

/** The row of tabs and their views apart, for a part that places each on its own. */
export function useTabs({ label, tabs, on = "light", selected: chosen, onSelect }: TabsProps) {
  const id = useId();
  const list = useRef<HTMLDivElement>(null);
  const [own, setOwn] = useState(tabs[0].id);
  const selected = chosen ?? own;
  const setSelected = (id: string) => {
    setOwn(id);
    onSelect?.(id);
  };

  function move(event: KeyboardEvent<HTMLDivElement>) {
    const at = tabs.findIndex((tab) => tab.id === selected);
    const to = {
      ArrowLeft: (at + tabs.length - 1) % tabs.length,
      ArrowRight: (at + 1) % tabs.length,
      Home: 0,
      End: tabs.length - 1,
    }[event.key];
    if (to === undefined) return;
    event.preventDefault();
    setSelected(tabs[to].id);
    list.current?.querySelectorAll<HTMLElement>('[role="tab"]')[to].focus();
  }

  const row = (
    <div
      ref={list}
      role="tablist"
      aria-label={label}
      onKeyDown={move}
      className={`flex gap-1 overflow-x-auto ${looks[on].row}`}
    >
      {tabs.map((tab) => (
        <button
          key={tab.id}
          type="button"
          role="tab"
          id={`${id}-tab-${tab.id}`}
          aria-controls={`${id}-panel-${tab.id}`}
          aria-selected={tab.id === selected}
          tabIndex={tab.id === selected ? 0 : -1}
          onClick={() => setSelected(tab.id)}
          className={`relative min-h-11 shrink-0 cursor-pointer border-b-3 px-3.5 font-[650] whitespace-nowrap ease-(--motion-ease) focus-visible:-outline-offset-2 motion-safe:transition-colors motion-safe:duration-(--motion-duration) ${
            looks[on][tab.id === selected ? "selected" : "other"]
          }`}
        >
          {tab.label}
          {tab.marked && (
            <>
              <span
                aria-hidden
                className={`ml-1.5 inline-block size-2 rounded-full align-middle ${looks[on].dot}`}
              />
              <span className="sr-only">, {tab.marked}</span>
            </>
          )}
        </button>
      ))}
    </div>
  );
  const views = tabs.map((tab) => (
    <div
      key={tab.id}
      role="tabpanel"
      id={`${id}-panel-${tab.id}`}
      aria-labelledby={`${id}-tab-${tab.id}`}
      hidden={tab.id !== selected}
    >
      {tab.content}
    </div>
  ));
  return { row, views };
}
