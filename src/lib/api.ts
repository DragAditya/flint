import { invoke } from "@tauri-apps/api/core";

export const isTauri =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * Every backend call goes through here. Outside the desktop shell the dev-only
 * mock answers so the UI can be iterated in a browser. Production builds that
 * are not running in Tauri fail loudly instead of showing invented data.
 */
export async function call<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  if (isTauri) {
    return invoke<T>(command, args);
  }
  if (import.meta.env.DEV) {
    const { mockInvoke } = await import("./mock");
    return mockInvoke<T>(command, args);
  }
  throw new Error("Flint must run inside its desktop shell.");
}
