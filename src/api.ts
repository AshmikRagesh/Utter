// Talks to the Rust side. Outside Tauri (a plain browser, for design work with
// `npm run dev`) it falls back to sample data in mock.ts.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

const inTauri = "__TAURI_INTERNALS__" in window;

export async function call<T = void>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (inTauri) return invoke<T>(command, args);
  const mock = await import("./mock");
  return mock.mockCall(command, args) as T;
}

export async function on<T>(event: string, handler: (payload: T) => void): Promise<() => void> {
  if (inTauri) return listen<T>(event, (e) => handler(e.payload));
  const mock = await import("./mock");
  return mock.mockOn(event, handler as (payload: unknown) => void);
}
