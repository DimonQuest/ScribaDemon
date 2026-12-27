export type Metrics = {
  mic: "recording" | "testing" | "off" | null;
  ram: number | null;
  ms: number | null;
  duration: number | null;
  latency?: number | null;
};

export function report(data: Metrics) {
  const valid = (value:number|null): value is number => value !== null && Number.isSafeInteger(value) && value >= 0;
  return {
    microphone: data.mic === "off" || data.mic === "recording" || data.mic === "testing" ? data.mic : null,
    engine: "Vosk",
    device: "CPU",
    ramMiB: !valid(data.ram) ? null : Math.round(data.ram/1048576),
    vramMiB: null,
    speed: valid(data.duration) && valid(data.ms) && data.duration && data.ms ? Number((data.duration/data.ms).toFixed(2)) : null,
    latencyMs: valid(data.latency ?? data.ms) ? data.latency ?? data.ms : null
  };
}
