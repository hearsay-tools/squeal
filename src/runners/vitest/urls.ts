import { fileURLToPath } from "node:url";
import type { AbsolutePath } from "../../core/types/common.js";

/** The path a module URL of a Vite server starts from, without its query. `null` when it names none. */
export function fileOfUrl(url: string): AbsolutePath | null {
  if (url.includes("\0")) return null;
  const path = url.replace(/[?#].*$/s, "");
  if (path.startsWith("file:")) {
    try {
      return fileURLToPath(path);
    } catch {
      return null;
    }
  }
  if (path.startsWith("/@fs/")) return path.slice("/@fs".length);
  return path.startsWith("/") && !path.startsWith("/@") ? path : null;
}
