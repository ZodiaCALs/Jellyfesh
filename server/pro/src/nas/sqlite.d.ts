// What d1.ts uses of node:sqlite. The types of Node that the tests' tools bring are older than it.

declare module 'node:sqlite' {
  type Value = string | number | null;

  interface StatementSync {
    all(...values: Value[]): Record<string, unknown>[];
    run(...values: Value[]): { changes: number | bigint; lastInsertRowid: number | bigint };
    columns(): { name: string }[];
  }

  export class DatabaseSync {
    constructor(path: string);
    exec(sql: string): void;
    prepare(sql: string): StatementSync;
    close(): void;
  }
}
