// Keep the screen on. A phone that dims in the middle of a lesson drops the link,
// and a big screen that goes to sleep shows the class nothing.

/** Hold the screen awake until the returned function is called. Does nothing where the browser cannot. */
export function keepAwake(): () => void {
  let lock: WakeLockSentinel | null = null;
  let done = false;
  const take = async () => {
    if (done || lock || typeof navigator === "undefined" || !("wakeLock" in navigator) || document.visibilityState !== "visible") return;
    try {
      const held = await navigator.wakeLock.request("screen");
      if (done) return void held.release().catch(() => {});
      lock = held;
      held.addEventListener("release", () => {
        if (lock === held) lock = null;
      });
    } catch {
      // Refused (low battery, say): the screen follows its usual timer.
    }
  };
  // The browser lets go of the lock when the page is hidden: take it again when it comes back.
  const back = () => void take();
  document.addEventListener("visibilitychange", back);
  void take();
  return () => {
    done = true;
    document.removeEventListener("visibilitychange", back);
    void lock?.release().catch(() => {});
    lock = null;
  };
}
