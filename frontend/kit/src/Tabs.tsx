import { useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";

interface Tab {
  id: string;
  label: string;
  content: ReactNode;
}

interface TabsProps {
  /** What the tabs choose between, read out by screen readers. */
  label: string;
  /** At least one; the first is selected to begin with. */
  tabs: Tab[];
}

const look = {
  selected: "border-primary font-semibold",
  other: "border-transparent text-text/70 hover:bg-primary/8 hover:text-text",
};

/**
 * One of several views, picked in a row above it. The arrow keys, Home and End
 * move between the tabs, and the Tab key goes on into the view. A view that is
 * not shown keeps what was typed in it.
 */
export function Tabs({ label, tabs }: TabsProps) {
  const id = useId();
  const list = useRef<HTMLDivElement>(null);
  const [selected, setSelected] = useState(tabs[0].id);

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

  return (
    <div className="flex flex-col gap-4">
      <div
        ref={list}
        role="tablist"
        aria-label={label}
        onKeyDown={move}
        className="flex flex-wrap gap-1 border-b border-text/15"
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
            className={`-mb-px cursor-pointer border-b-2 px-4 py-2 ease-out motion-safe:transition-colors motion-safe:duration-150 ${
              look[tab.id === selected ? "selected" : "other"]
            }`}
          >
            {tab.label}
          </button>
        ))}
      </div>
      {tabs.map((tab) => (
        <div
          key={tab.id}
          role="tabpanel"
          id={`${id}-panel-${tab.id}`}
          aria-labelledby={`${id}-tab-${tab.id}`}
          hidden={tab.id !== selected}
        >
          {tab.content}
        </div>
      ))}
    </div>
  );
}
