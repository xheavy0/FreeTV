// Builds the program and its installer. Rust writes the paths of the sources into
// the program; they are shortened here, or it would carry the name of who built it.
import { spawnSync } from "node:child_process";
import { homedir } from "node:os";
import { resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const flags = [`--remap-path-prefix=${homedir()}=~`, `--remap-path-prefix=${root}=freetv`];
const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") };
const cli = resolve(root, "node_modules/@tauri-apps/cli/tauri.js");
process.exit(spawnSync(process.execPath, [cli, "build", ...process.argv.slice(2)], { cwd: root, env, stdio: "inherit" }).status ?? 1);
