"use client";

// If anything in the workspace throws, the work is still safe in IndexedDB.
// Offer the two ways forward instead of a dead page.
export default function WorkspaceError({ error, reset }: { error: Error; reset: () => void }) {
  return (
    <main className="fixed inset-0 grid place-items-center bg-paper p-4">
      <div className="panel w-[min(30rem,100%)] p-6" role="alert">
        <h1 className="mb-1.5 text-[1.4em] font-semibold tracking-[-0.015em]">Something in this workspace broke</h1>
        <p className="text-ink-2">Your drawing was saved before this happened. Try opening it again. If it breaks again, start a new workspace: the old one stays in the workspace list.</p>
        <p className="num mt-2 text-[0.9em] text-ink-3">{error.message}</p>
        <div className="mt-4 flex gap-2">
          <button type="button" className="btn btn-primary" onClick={reset}>
            Open it again
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => {
              try {
                localStorage.removeItem("forma-last");
              } catch {}
              location.assign(location.pathname);
            }}
          >
            Start a new workspace
          </button>
        </div>
      </div>
    </main>
  );
}
