#!/usr/bin/env bun
// The entry of the `moveby` command: the one place that exits the process. It reads the subcommand.
// Everything else is `run`, which a test can call.
import { run, USAGE } from "./command";
import type { Io } from "./shell";

const io: Io = {
  cwd: process.cwd(),
  out: (line) => console.log(line),
  err: (line) => console.error(line),
};
const [command, ...args] = process.argv.slice(2);
if (command !== "build") {
  io.err(`moveby: unknown command "${command ?? ""}"`);
  io.err(USAGE);
  process.exit(2);
}
process.exit(await run(args, io));
