import { homedir } from "node:os";
import { resolve } from "node:path";

/** The repository root. Tools resolve every path from here, not from the working directory. */
export const root = resolve(import.meta.dirname, "../..");

/** The file name suffix of executables on this platform. */
export const exe = process.platform === "win32" ? ".exe" : "";

/** The debug build of the verification host, built by `vp run build:lab`. */
export const labBinary = resolve(root, `target/debug/fetchlet-lab${exe}`);

/** The optimized verification host for conformance, built by `vp run build:lab-release`. */
export const releaseLabBinary = resolve(root, `target/release/fetchlet-lab${exe}`);

/** The debug build of an example's Rust server. */
export function exampleBinary(name: string, profile: "debug" | "release" = "debug"): string {
  return resolve(root, `target/${profile}/example-${name}${exe}`);
}

/**
 * `text` without the paths of this machine: paths in the repository become
 * relative to its root, and the home directory becomes `~`.
 */
export function withoutLocalPaths(text: string): string {
  return text
    .replace(localDirectory(root, "[\\\\/]+"), "")
    .replace(localDirectory(root, "(?![\\w.-])"), ".")
    .replace(localDirectory(homedir(), "(?![\\w.-])"), "~");
}

/** Matches a directory with either separator, escaped or not, or as a file URL. */
function localDirectory(directory: string, end: string): RegExp {
  const path = directory
    .split(/[\\/]+/)
    .map((segment) => segment.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
    .join("[\\\\/]+");
  const flags = process.platform === "win32" ? "gi" : "g";
  return new RegExp(`(?<![\\w.~-])(?:file:/{2,3})?${path}${end}`, flags);
}

/** Tool downloads and scratch installs, kept out of the repository. */
export const toolCache = resolve(root, ".cache/tools");
