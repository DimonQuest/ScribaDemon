export type Capture = {
  phase: "off" | "opening" | "testing" | "recording" | "processing";
  level: number;
  text?: string;
  preview?: string;
  error?: string;
};

type Backend = {
  start(device: string | null, model: string | null): Promise<number>;
  level(id: number): Promise<number | null>;
  preview?(id: number): Promise<string>;
  stop(id: number): Promise<string>;
  cancel(id: number): Promise<void>;
};

export function recording(api: Backend, changed: (next: Capture) => void = () => {}) {
  let current: Capture = {phase:"off", level:0};
  let version = 0;
  let id: number | undefined;
  let latestPreview = 0;
  function show(next: Capture) {
    current = next;
    changed(next);
  }
  function fail(error: unknown) {
    show({phase:"off", level:0, error:String(error)});
  }
  return {
    state: () => current,
    async start(device: string | null, model: string | null) {
      if (current.phase !== "off") return;
      const generation = ++version;
      show({phase:"opening", level:0});
      try {
        const handle = await api.start(device, model);
        if (generation !== version) return await api.cancel(handle);
        id = handle;
        show({phase:model === null ? "testing" : "recording", level:0});
      } catch (e) {
        if (generation === version) fail(e);
      }
    },
    async cancel() {
      const generation = ++version;
      const session = id;
      id = undefined;
      show({phase:"off", level:0});
      try {
        if (session !== undefined) await api.cancel(session);
      } catch (e) {
        if (generation === version) fail(e);
      }
    },
    async poll() {
      const session = id;
      if (session === undefined) return;
      try {
        const level = await api.level(session);
        if (id !== session) return;
        if (level === null) return this.stop();
        show({...current, level});
        if (api.preview && current.phase === "recording") {
          const request = ++latestPreview;
          const preview = await api.preview(session).catch(() => undefined);
          if (id === session && request === latestPreview && preview !== undefined) {
            show({...current, preview});
          }
        }
      } catch (e) {
        if (id !== session) return;
        id = undefined;
        fail(e);
        await api.cancel(session).catch(() => {});
      }
    },
    async stop() {
      if (id === undefined) return;
      const session = id;
      const generation = ++version;
      id = undefined;
      show({phase:"processing", level:0});
      try {
        const text = await api.stop(session);
        if (generation === version) show({phase:"off", level:0, text});
      } catch (e) {
        if (generation === version) fail(e);
      }
    }
  };
}
