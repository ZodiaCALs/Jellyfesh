// D1's interface over one SQLite file, with the SQLite that Node has built in (ADR-0058 §1): what the
// server's code uses of D1, and nothing else. A statement or a batch runs from its first to its last
// row before anything else in the process does, so a batch is as atomic here as it is on Cloudflare.

import { DatabaseSync } from 'node:sqlite';

type Value = string | number | boolean | null;

/** What a statement answers, as D1 has it. */
interface Result {
  success: true;
  results: Record<string, unknown>[];
  meta: { changes: number; last_row_id: number };
}

class Statement {
  constructor(
    private readonly db: DatabaseSync,
    private readonly sql: string,
    private readonly values: Value[] = [],
  ) {}

  bind(...values: Value[]): Statement {
    return new Statement(this.db, this.sql, values);
  }

  execute(): Result {
    // As strict as D1, which binds neither too few values nor too many, nor what isn't there.
    const wanted = Math.max(0, ...Array.from(this.sql.matchAll(/\?(\d+)/g), (match) => Number(match[1])));
    if (this.values.length !== wanted) throw new Error(`wrong number of values for a statement: ${this.values.length} instead of ${wanted}`);
    if (this.values.includes(undefined as never)) throw new TypeError('undefined is no value for a statement');
    const values = this.values.map((value) => (typeof value === 'boolean' ? Number(value) : value));
    const statement = this.db.prepare(this.sql);
    if (statement.columns().length > 0) return { success: true, results: statement.all(...values), meta: { changes: 0, last_row_id: 0 } };
    const { changes, lastInsertRowid } = statement.run(...values);
    return { success: true, results: [], meta: { changes: Number(changes), last_row_id: Number(lastInsertRowid) } };
  }

  async all(): Promise<Result> {
    return this.execute();
  }

  async run(): Promise<Result> {
    return this.execute();
  }

  async first(): Promise<Record<string, unknown> | null> {
    return this.execute().results[0] ?? null;
  }
}

/** A migration: the name of its file, and its statements. */
export interface Migration {
  name: string;
  sql: string;
}

export class Database {
  private readonly db: DatabaseSync;

  /** Opens the file, or makes it, and brings its tables up to date. */
  constructor(path: string, migrations: Migration[]) {
    this.db = new DatabaseSync(path);
    try {
      // What SQLite would put into temporary files stays in memory: the container's disk is not for it.
      this.db.exec('PRAGMA busy_timeout = 5000; PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA temp_store = MEMORY;');
      this.migrate(migrations);
    } catch (error) {
      this.db.close();
      throw error;
    }
  }

  /** Applies what isn't yet, in order, and notes it where D1 does (so a copy of the one reads as the
   * other). */
  private migrate(migrations: Migration[]): void {
    this.db.exec('CREATE TABLE IF NOT EXISTS d1_migrations (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT UNIQUE, applied_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP NOT NULL)');
    const applied = this.db.prepare('SELECT name FROM d1_migrations').all().map((row) => String(row.name));
    const unknown = applied.find((name) => !migrations.some((migration) => migration.name === name));
    if (unknown) throw new Error(`a newer version of this server made it (${unknown}). Use that version or a later one`);
    for (const { name, sql } of migrations) {
      if (applied.includes(name)) continue;
      this.atomically(() => {
        this.db.exec(sql);
        this.db.prepare('INSERT INTO d1_migrations (name) VALUES (?)').run(name);
      });
    }
  }

  private atomically<T>(work: () => T): T {
    this.db.exec('BEGIN IMMEDIATE');
    try {
      const result = work();
      this.db.exec('COMMIT');
      return result;
    } catch (error) {
      this.db.exec('ROLLBACK');
      throw error;
    }
  }

  prepare(sql: string): Statement {
    return new Statement(this.db, sql);
  }

  async batch(statements: Statement[]): Promise<Result[]> {
    return this.atomically(() => statements.map((statement) => statement.execute()));
  }

  /** Writes what is still in the log into the file itself, so that a copy of it has everything. */
  settle(): void {
    this.db.exec('PRAGMA wal_checkpoint(TRUNCATE)');
  }

  close(): void {
    this.db.close();
  }
}
