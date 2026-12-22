import { useState } from "react";
import { groupRefusal } from "./groupRefusals";

/** Makes changes; `onChanged` follows each one, refused or not. */
export function useGroupChange(onChanged: () => Promise<void>) {
  const [message, setMessage] = useState<string | null>(null);
  const [waiting, setWaiting] = useState(false);

  /**
   * False when the change was refused or failed. `failed` is shown if the
   * server gives no account of that.
   */
  async function change(call: () => Promise<void>, failed: string): Promise<boolean> {
    setMessage(null);
    setWaiting(true);
    try {
      await call();
      return true;
    } catch (error) {
      setMessage(groupRefusal(error, failed));
      return false;
    } finally {
      // The buttons wait for the list too, so that they never offer what was just done
      await onChanged();
      setWaiting(false);
    }
  }

  return { message, waiting, change };
}
