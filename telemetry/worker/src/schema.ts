// The upload schema (#253), version 1. docs/TELEMETRY.md describes it for
// the game's side (#254). Anything that doesn't match is refused with a
// reason; nothing is stored from a batch that fails.

export const SCHEMA_VERSION = 1;

export const LIMITS = {
  requestBytes: 256 * 1024,
  fileBytes: 128 * 1024,
  eventsPerBatch: 200,
  filesPerBatch: 10,
  dataKeys: 32,
  dataStringChars: 200,
  dataBytes: 4 * 1024,
  eventsPerDay: 500,
  filesPerDay: 50,
} as const;

/** Event types, and whether each must name a game. */
export const EVENT_TYPES: Record<string, "game" | "no-game" | "either"> = {
  session_start: "no-game",
  session_end: "no-game",
  game_start: "game",
  election: "game",
  game_over: "game",
  crash: "either",
};

/** File kinds and how they're stored. */
export const FILE_KINDS: Record<string, { ext: string; contentType: string; json: boolean }> = {
  replay: { ext: "json", contentType: "application/json", json: true },
  timing: { ext: "json", contentType: "application/json", json: true },
  crash_log: { ext: "log", contentType: "text/plain; charset=utf-8", json: false },
};

export interface TelemetryEvent {
  seq: number;
  type: string;
  date: string;
  game_id?: string;
  data: Record<string, string | number | boolean | null>;
}

export interface TelemetryFile {
  kind: string;
  /** The game's ID for a replay or timing file; a fresh ID for a crash log. */
  id: string;
  body: string;
}

export interface Batch {
  schema_version: number;
  install_id: string;
  install_secret: string;
  game_version: string;
  events: TelemetryEvent[];
  files: TelemetryFile[];
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const SECRET = /^[0-9a-f]{64}$/;
// e.g. "v0.0.4 (1a2b3c4)", the string on the title screen.
const VERSION = /^[0-9A-Za-z.+() -]{1,40}$/;
const DATE = /^\d{4}-\d{2}-\d{2}$/;

export function isUuid(s: unknown): s is string {
  return typeof s === "string" && UUID.test(s);
}

export function isSecret(s: unknown): s is string {
  return typeof s === "string" && SECRET.test(s);
}

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

/** A calendar date no more than 400 days old and at most 2 days ahead. */
function plausibleDate(s: string, today: Date): boolean {
  if (!DATE.test(s)) return false;
  const d = new Date(`${s}T00:00:00Z`);
  if (Number.isNaN(d.getTime()) || d.toISOString().slice(0, 10) !== s) return false;
  const days = (d.getTime() - today.getTime()) / 86_400_000;
  return days >= -400 && days <= 2;
}

function checkData(data: unknown, where: string): string | null {
  if (!isPlainObject(data)) return `${where}.data must be an object`;
  const keys = Object.keys(data);
  if (keys.length > LIMITS.dataKeys) return `${where}.data has more than ${LIMITS.dataKeys} keys`;
  for (const k of keys) {
    if (!/^[a-z][a-z0-9_]{0,39}$/.test(k)) return `${where}.data key "${k.slice(0, 40)}" is not snake_case`;
    const v = data[k];
    if (typeof v === "string") {
      if (v.length > LIMITS.dataStringChars) return `${where}.data.${k} is longer than ${LIMITS.dataStringChars} chars`;
    } else if (typeof v === "number") {
      if (!Number.isFinite(v)) return `${where}.data.${k} is not a finite number`;
    } else if (typeof v !== "boolean" && v !== null) {
      return `${where}.data.${k} must be a string, number, boolean or null`;
    }
  }
  if (JSON.stringify(data).length > LIMITS.dataBytes) return `${where}.data is larger than ${LIMITS.dataBytes} bytes`;
  return null;
}

function checkReplay(v: unknown): boolean {
  return (
    isPlainObject(v) &&
    typeof v.format === "number" &&
    typeof v.content_version === "string" &&
    typeof v.seed === "number" &&
    Array.isArray(v.actions)
  );
}

function checkTiming(v: unknown): boolean {
  return Array.isArray(v) && v.every((x) => typeof x === "number" && Number.isFinite(x) && x >= 0 && x <= 900);
}

/** Validate a parsed body. Returns the batch, or the first problem found. */
export function validate(body: unknown, today: Date): { batch: Batch } | { error: string } {
  if (!isPlainObject(body)) return { error: "body must be a JSON object" };
  if (body.schema_version !== SCHEMA_VERSION) return { error: `schema_version must be ${SCHEMA_VERSION}` };
  if (!isUuid(body.install_id)) return { error: "install_id must be a lowercase UUID" };
  if (!isSecret(body.install_secret)) return { error: "install_secret must be 64 lowercase hex chars" };
  if (typeof body.game_version !== "string" || !VERSION.test(body.game_version))
    return { error: "game_version is missing or malformed" };
  const events = body.events ?? [];
  const files = body.files ?? [];
  if (!Array.isArray(events)) return { error: "events must be an array" };
  if (!Array.isArray(files)) return { error: "files must be an array" };
  if (events.length > LIMITS.eventsPerBatch) return { error: `more than ${LIMITS.eventsPerBatch} events` };
  if (files.length > LIMITS.filesPerBatch) return { error: `more than ${LIMITS.filesPerBatch} files` };
  if (events.length === 0 && files.length === 0) return { error: "batch is empty" };

  const seqs = new Set<number>();
  for (const [i, e] of events.entries()) {
    const at = `events[${i}]`;
    if (!isPlainObject(e)) return { error: `${at} must be an object` };
    if (!Number.isSafeInteger(e.seq) || (e.seq as number) < 0) return { error: `${at}.seq must be a non-negative integer` };
    if (seqs.has(e.seq as number)) return { error: `${at}.seq repeats within the batch` };
    seqs.add(e.seq as number);
    if (typeof e.type !== "string" || !(e.type in EVENT_TYPES)) return { error: `${at}.type is not a known event type` };
    if (typeof e.date !== "string" || !plausibleDate(e.date, today)) return { error: `${at}.date must be a recent YYYY-MM-DD` };
    const needs = EVENT_TYPES[e.type];
    if (e.game_id !== undefined && !isUuid(e.game_id)) return { error: `${at}.game_id must be a lowercase UUID` };
    if (needs === "game" && e.game_id === undefined) return { error: `${at}: ${e.type} needs a game_id` };
    if (needs === "no-game" && e.game_id !== undefined) return { error: `${at}: ${e.type} takes no game_id` };
    const bad = checkData(e.data ?? {}, at);
    if (bad) return { error: bad };
  }

  const fileIds = new Set<string>();
  for (const [i, f] of files.entries()) {
    const at = `files[${i}]`;
    if (!isPlainObject(f)) return { error: `${at} must be an object` };
    if (typeof f.kind !== "string" || !(f.kind in FILE_KINDS)) return { error: `${at}.kind is not a known file kind` };
    if (!isUuid(f.id)) return { error: `${at}.id must be a lowercase UUID` };
    if (fileIds.has(`${f.kind}/${f.id}`)) return { error: `${at} repeats a file within the batch` };
    fileIds.add(`${f.kind}/${f.id}`);
    if (typeof f.body !== "string" || f.body.length === 0) return { error: `${at}.body must be a non-empty string` };
    if (new TextEncoder().encode(f.body).length > LIMITS.fileBytes)
      return { error: `${at}.body is larger than ${LIMITS.fileBytes} bytes` };
    if (FILE_KINDS[f.kind].json) {
      let parsed: unknown;
      try {
        parsed = JSON.parse(f.body);
      } catch {
        return { error: `${at}.body is not valid JSON` };
      }
      if (f.kind === "replay" && !checkReplay(parsed)) return { error: `${at}.body is not a replay` };
      if (f.kind === "timing" && !checkTiming(parsed)) return { error: `${at}.body is not a list of seconds (0-900)` };
    }
  }

  return {
    batch: {
      schema_version: SCHEMA_VERSION,
      install_id: body.install_id,
      install_secret: body.install_secret,
      game_version: body.game_version,
      events: events.map((e) => ({ ...(e as unknown as TelemetryEvent), data: (e as { data?: TelemetryEvent["data"] }).data ?? {} })),
      files: files as unknown as TelemetryFile[],
    },
  };
}
