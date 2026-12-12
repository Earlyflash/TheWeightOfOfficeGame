// Read-only access to the telemetry database (#262).
//
// A D1 binding can't be made read-only, so every panel query goes through
// this wrapper instead of the binding itself: one statement, starting with
// SELECT or WITH, with no keyword that could change anything. The one write
// the dashboard makes (storing a report, src/reports.ts) doesn't use it.

const WRITE_WORDS =
  /\b(insert|update|delete|replace|upsert|drop|alter|create|attach|detach|pragma|vacuum|reindex|analyze|savepoint|release|begin|commit|rollback)\b/i;

export class ReadOnlyError extends Error {}

/** Throws unless `sql` is a single read-only query. */
export function assertReadOnly(sql: string): void {
  if (!/^\s*(select|with)\b/i.test(sql)) throw new ReadOnlyError("only SELECT queries may run");
  if (sql.includes(";")) throw new ReadOnlyError("one statement only");
  if (sql.includes("--") || sql.includes("/*")) throw new ReadOnlyError("no comments in queries");
  if (WRITE_WORDS.test(sql)) throw new ReadOnlyError("query contains a write keyword");
}

export class ReadOnlyDb {
  /** Database size in bytes, from the last query's metadata. */
  sizeBytes: number | null = null;

  constructor(private readonly db: D1Database) {}

  async all<T>(sql: string, ...params: unknown[]): Promise<T[]> {
    assertReadOnly(sql);
    const res = await this.db
      .prepare(sql)
      .bind(...params)
      .all<T>();
    const size = (res.meta as { size_after?: number }).size_after;
    if (typeof size === "number") this.sizeBytes = size;
    return res.results;
  }

  async first<T>(sql: string, ...params: unknown[]): Promise<T | null> {
    return (await this.all<T>(sql, ...params))[0] ?? null;
  }
}
