import type { Receipt } from "./recording";

export type PlaceDraft = {
  id: number;
  title: string;
  text: string;
  place?: string | null;
  /** Revision returned by the store; every save must send the current one. */
  version?: number;
};
export type PlaceReceipt = Receipt;

export type PlaceState = {
  /** Place of the draft currently shown. */
  place?: string;
  draft?: PlaceDraft;
  /** The focused place is unknown, so nothing is selected automatically. */
  ambiguous: boolean;
  dirty: boolean;
  saving: boolean;
  busy: boolean;
  status: "idle" | "saved" | "error" | "removed" | "conflict";
  /** Why the last save failed: another revision exists or the draft was deleted. */
  conflict?: "stale" | "deleted";
  receipt?: PlaceReceipt;
  /** Manual choices offered when the current place cannot be identified. */
  choices?: PlaceDraft[];
};

export type PlaceBackend = {
  focused(): Promise<string | null>;
  get(place: string): Promise<PlaceDraft | null>;
  save(place: string, title: string, text: string, expectedVersion: number): Promise<number>;
  remove(place: string): Promise<void>;
  insert(place: string, text: string, confirm: boolean): Promise<PlaceReceipt>;
  /** Captures the target of the place while that place is focused. */
  prepare?(place: string): Promise<boolean>;
  list?(): Promise<PlaceDraft[]>;
};

/**
 * Client state for independent place drafts. The microphone is never started
 * from here: «Continue» is an explicit user action in the UI. A late result
 * from another place changes only that place's stored draft, which is reloaded
 * on return or after a finished capture; unsaved edits are never overwritten.
 */
export function placeDrafts(api: PlaceBackend, changed: (next: PlaceState) => void = () => {}) {
  let current: PlaceState = {
    ambiguous: false,
    dirty: false,
    saving: false,
    busy: false,
    status: "idle",
  };
  let generation = 0;
  let activeSave: Promise<void> | null = null;
  let saveRequested = false;

  function show(next: PlaceState) {
    current = next;
    changed(next);
  }

  function patch(next: Partial<PlaceState>) {
    show({ ...current, ...next });
  }

  async function saveNow(): Promise<void> {
    if (activeSave) {
      saveRequested = true;
      return activeSave;
    }
    activeSave = (async () => {
      do {
        saveRequested = false;
        const place = current.place;
        const draft = current.draft;
        if (!place || !draft) break;
        const text = draft.text;
        const title = draft.title;
        const version = draft.version ?? 0;
        const token = generation;
        patch({ saving: true, status: "idle", conflict: undefined });
        try {
          const id = await api.save(place, title, text, version);
          if (generation !== token || current.place !== place) break;
          const unchanged = current.draft?.text === text;
          patch({
            draft: current.draft
              ? {
                  ...current.draft,
                  id,
                  place: current.draft.place ?? place,
                  version: version + 1,
                }
              : current.draft,
            dirty: !unchanged,
            saving: false,
            status: unchanged ? "saved" : "idle",
            conflict: undefined,
          });
        } catch (error) {
          if (generation === token && current.place === place) {
            const code = String(error);
            if (code === "conflict" || code === "deleted") {
              // Keep the local edit and let the user decide whether to reload;
              // never overwrite a newer revision or resurrect a deleted draft.
              patch({
                saving: false,
                status: "conflict",
                conflict: code === "deleted" ? "deleted" : "stale",
              });
            } else {
              patch({ saving: false, status: "error" });
            }
          }
          break;
        }
      } while (saveRequested && current.draft);
      patch({ saving: false });
    })().finally(() => {
      activeSave = null;
    });
    return activeSave;
  }

  return {
    state: () => current,

    /** Saves one pending edit. Re-entrant calls collapse into one follow-up save. */
    save: saveNow,

    edit(text: string) {
      const draft = current.draft;
      if (!draft || !current.place) return;
      show({
        ...current,
        draft: { ...draft, text },
        dirty: true,
        status: "idle",
        conflict: undefined,
        receipt: undefined,
      });
    },

    /**
     * Polls the focused input place. A known place replaces the shown draft;
     * an unknown place keeps the last draft visible but marks it ambiguous and
     * never selects or inserts anything automatically.
     */
    async sync(): Promise<void> {
      if (current.busy) return;
      let focused: string | null;
      try {
        focused = await api.focused();
      } catch {
        focused = null;
      }
      if (focused === null) {
        if (!current.ambiguous) patch({ ambiguous: true });
        return;
      }
      const same = focused === current.place;
      const wasAmbiguous = current.ambiguous;
      if (same && !wasAmbiguous) return;
      if (same && current.dirty) {
        // The user is still editing this place; do not reload their text.
        patch({ ambiguous: false });
        if (current.draft && api.prepare) void api.prepare(focused).catch(() => false);
        return;
      }
      if (!same && current.place && current.dirty) await saveNow();
      const token = ++generation;
      let draft: PlaceDraft | null;
      try {
        draft = await api.get(focused);
      } catch {
        if (generation === token) patch({ ambiguous: false, status: "error" });
        return;
      }
      if (token !== generation || current.busy) return;
      show({
        ...current,
        place: focused,
        draft: draft ?? undefined,
        ambiguous: false,
        dirty: false,
        saving: false,
        status: "idle",
        conflict: undefined,
        receipt: undefined,
        choices: undefined,
      });
      if (draft && api.prepare) void api.prepare(focused).catch(() => false);
    },

    /** Reloads the shown place draft after the coordinator finished a fragment. */
    async refresh(): Promise<void> {
      const place = current.place;
      if (!place) return;
      if (current.dirty) {
        await saveNow();
        return;
      }
      const token = generation;
      let draft: PlaceDraft | null;
      try {
        draft = await api.get(place);
      } catch {
        if (generation === token && current.place === place) patch({ status: "error" });
        return;
      }
      if (token !== generation || current.place !== place || current.dirty || current.busy) return;
      patch({
        draft: draft ?? undefined,
        status: "idle",
        conflict: undefined,
        receipt: undefined,
      });
    },

    /**
     * Explicitly discards the local edit and loads the latest stored revision.
     * Used after a save conflict, when the server holds a newer fragment or
     * the draft was deleted.
     */
    async reload(): Promise<void> {
      const place = current.place;
      if (!place || current.busy) return;
      const token = ++generation;
      let draft: PlaceDraft | null;
      try {
        draft = await api.get(place);
      } catch {
        if (token === generation && current.place === place) patch({ status: "error" });
        return;
      }
      if (token !== generation || current.place !== place || current.busy) return;
      show({
        ...current,
        draft: draft ?? undefined,
        dirty: false,
        saving: false,
        status: "idle",
        conflict: undefined,
        receipt: undefined,
      });
    },

    async remove(): Promise<void> {
      const place = current.place;
      if (!place || current.busy) return;
      patch({ busy: true, status: "idle", receipt: undefined });
      try {
        await api.remove(place);
      } catch {
        if (current.place === place) patch({ busy: false, status: "error" });
        return;
      }
      if (current.place !== place) return;
      generation++;
      show({
        ...current,
        draft: undefined,
        dirty: false,
        saving: false,
        busy: false,
        status: "removed",
        conflict: undefined,
        receipt: undefined,
      });
    },

    /**
     * Explicit insertion. The text is saved first so the stored draft carries
     * manual edits. A successful insertion resolves (deletes) the draft; a
     * confirmation, manual or unknown result keeps it for an explicit retry.
     */
    async insert(confirm = false): Promise<void> {
      if (current.busy || !current.place || !current.draft) return;
      if (!current.draft.text.trim()) return;
      patch({ busy: true, status: "idle", conflict: undefined, receipt: undefined });
      if (current.dirty) await saveNow();
      const place = current.place;
      const draft = current.draft;
      if (!place || !draft) {
        patch({ busy: false });
        return;
      }
      if (current.dirty) {
        // The save detected a conflict: inserting the stale local text would
        // overwrite or resolve a revision the user has not seen yet.
        patch({ busy: false });
        return;
      }
      let receipt: PlaceReceipt;
      try {
        receipt = await api.insert(place, draft.text, confirm);
      } catch {
        receipt = "unknown";
      }
      if (current.place !== place) return;
      if (receipt !== "inserted") {
        patch({ busy: false, receipt });
        return;
      }
      try {
        await api.remove(place);
      } catch {
        if (current.place === place) patch({ busy: false, receipt: "inserted", status: "error" });
        return;
      }
      if (current.place !== place) return;
      generation++;
      show({
        ...current,
        draft: undefined,
        dirty: false,
        saving: false,
        busy: false,
        status: "saved",
        conflict: undefined,
        receipt: "inserted",
      });
    },

    /** Manual choice when the focused place cannot be identified. */
    choose(draft: PlaceDraft): void {
      if (!draft.place) return;
      generation++;
      show({
        ...current,
        place: draft.place,
        draft: { ...draft },
        dirty: false,
        saving: false,
        busy: false,
        status: "idle",
        conflict: undefined,
        receipt: undefined,
      });
    },

    async loadChoices(): Promise<void> {
      if (!api.list) {
        patch({ choices: [] });
        return;
      }
      try {
        const rows = await api.list();
        patch({ choices: rows.filter(row => row.place) });
      } catch {
        patch({ choices: [] });
      }
    },

    /** Clears a one-off insertion notice without touching the draft. */
    dismiss(): void {
      if (current.receipt === undefined) return;
      patch({ receipt: undefined });
    },
  };
}
