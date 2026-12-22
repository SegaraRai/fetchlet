// Describes why an evaluation failed for Rust (src/execution/outcome.rs), the
// same way on every engine.

/** A failure of the call itself, not an exception the application threw. */
export class CallFailure extends TypeError {
  readonly kind: "unknownExport" | "invalidResult";
  constructor(kind: CallFailure["kind"], message: string) {
    super(message);
    this.kind = kind;
  }
}

/** The string at `key`; a getter that throws counts as none. */
function readText(value: object, key: string): string | undefined {
  try {
    const text: unknown = (value as Record<string, unknown>)[key];
    return typeof text === "string" ? text : undefined;
  } catch {
    return undefined;
  }
}

function toText(value: unknown): string {
  try {
    return String(value);
  } catch {
    return "an exception that does not convert to a string";
  }
}

/** The failure as JSON behind a mark that no JSON text starts with. */
export function describeFailure(reason: unknown): string {
  if (reason instanceof CallFailure) {
    return `!${JSON.stringify({ kind: reason.kind, message: reason.message })}`;
  }
  const thrown =
    (typeof reason === "object" && reason !== null) || typeof reason === "function" ? reason : {};
  return `!${JSON.stringify({
    kind: "exception",
    name: readText(thrown, "name"),
    message: readText(thrown, "message") ?? toText(reason),
    code: readText(thrown, "code"),
    stack: readText(thrown, "stack"),
  })}`;
}
