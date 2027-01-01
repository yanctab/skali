import { Button, focusWhenGone, Message } from "@skali/kit";
import { calendarTexts } from "./texts";

interface FilterUnsavedProps {
  unsaved: boolean;
  onRetry: () => void;
}

/** Says that the filter or the view could not be saved, and saves it again. */
export function FilterUnsaved({ unsaved, onRetry }: FilterUnsavedProps) {
  if (!unsaved) return null;
  return (
    <div className="flex flex-col items-start gap-2">
      <Message>{calendarTexts.filterUnsaved}</Message>
      <Button
        variant="secondary"
        size="sm"
        onClick={(event) => {
          // The button goes once it is saved: the focus goes to the filters above
          const page = event.currentTarget.parentElement?.parentElement;
          focusWhenGone(event.currentTarget, () => [page?.querySelector("summary")]);
          onRetry();
        }}
      >
        {calendarTexts.saveAgain}
      </Button>
    </div>
  );
}
