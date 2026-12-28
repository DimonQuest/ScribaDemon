import type { TranslationInfo, TranslationResult } from "./translation";

export type Receipt = "inserted" | "confirm" | "manual" | "unknown";
export type Capture = {
  receipt?: Receipt;
  rendered?: string;
  session?: number;
  delivering?: boolean;
  phase: "off" | "opening" | "testing" | "recording" | "processing";
  level: number;
  text?: string;
  preview?: string;
  error?: string;
  translation?: TranslationInfo;
  /** Why external text enhancement failed; the source text was kept. */
  enhancement?: string;
};

type CommandOutcome = { text: string; cancel?: boolean };
type Backend = {
  /** Local formatting: dictionary, mode cleanup and punctuation. */
  format?(text:string): string;
  /** Dictionary replacements shared with the external enhancement path. */
  dictionary?(text: string): string;
  /** External text enhancement; only present when the user chose it. */
  enhance?(text: string): Promise<string>;
  commands?(text: string): CommandOutcome;
  translate?(session:number, text:string): Promise<TranslationResult>;
  deliver?(id:number, text:string, confirm:boolean): Promise<Receipt>;
  start(device: string | null, model: string | null): Promise<number>;
  level(id: number): Promise<number | null>;
  preview?(id: number): Promise<string>;
  stop(id: number): Promise<string>;
  cancel(id: number): Promise<void>;
  /** Persists a finished transcript (history). Never called for blank text. */
  record?(text: string): Promise<unknown>;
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
      if (current.delivering) return;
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
            const outcome = api.commands ? api.commands(preview) : {text: preview};
            if (outcome.cancel) return await this.cancel();
            show({...current, preview: outcome.text});
          }
        }
      } catch (e) {
        if (id !== session) return;
        id = undefined;
        fail(e);
        await api.cancel(session).catch(() => {});
      }
    },
    async confirm(session: number) {
      if (!api.deliver || current.receipt !== "confirm" || current.session !== session || !current.rendered || current.delivering) return;
      const previous = current;
      show({...previous, phase:"processing", delivering:true});
      const receipt = await api.deliver(session, previous.rendered!, true).catch(() => "unknown" as const);
      show({...previous, receipt});
    },
    async stop() {
      if (id === undefined) return;
      const session = id;
      const generation = ++version;
      id = undefined;
      show({phase:"processing", level:0});
      try {
        const raw = await api.stop(session);
        if (generation !== version) return;
        // Voice commands run first: they rewrite punctuation, lines and words and may
        // cancel the session, so formatting, translation and delivery see clean text.
        let text = raw;
        if (api.commands) {
          const outcome = api.commands(raw);
          if (outcome.cancel) return show({phase:"off", level:0});
          text = outcome.text;
        }
        if (!api.deliver || !text.trim()) return show({phase:"off", level:0, text});
        let rendered = text;
        let receipt: Receipt = "manual";
        let translation: TranslationInfo | undefined;
        let enhancement: string | undefined;
        try {
          if (api.enhance) {
            // The provider choice is exclusive: when external enhancement is
            // chosen, the local formatter is skipped. Dictionary replacements
            // stay local and run before the text can leave the computer; a
            // failure here throws before any request is built.
            const base = api.dictionary ? api.dictionary(text) : text;
            try {
              const enhanced = await api.enhance(base);
              if (generation !== version) return;
              rendered = enhanced;
            } catch (e) {
              if (generation !== version) return;
              enhancement = String(e);
              rendered = base;
            }
          } else {
            rendered = api.format ? api.format(text) : text;
          }
          if (api.translate && rendered.trim()) {
            try {
              const { text: translated, ...info } = await api.translate(session, rendered);
              if (generation !== version) return;
              translation = info;
              if (info.translated && typeof translated === "string" && translated.trim()) {
                rendered = translated;
              }
            } catch {
              if (generation !== version) return;
              translation = { status: "unavailable", translated: false };
            }
          }
          if (rendered.trim()) {
            show({...current, delivering:true});
            receipt = await api.deliver(session, rendered, false).catch(() => "unknown" as const);
          }
        } catch { receipt = "unknown"; }
        show({
          phase:"off", level:0, text, rendered, session, receipt,
          ...(translation ? {translation} : {}),
          ...(enhancement ? {enhancement} : {})
        });
        // History is best effort: a failed write must not affect the finished transcript.
        if (api.record && rendered.trim()) await api.record(rendered).catch(() => {});
      } catch (e) {
        if (generation === version) fail(e);
      }
    }
  };
}
