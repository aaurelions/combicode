#!/usr/bin/env node
"use strict";

// Runs the native combicode binary from the platform package that npm installed
// through optionalDependencies.

const { spawnSync } = require("node:child_process");

const { optionalDependencies = {} } = require("../package.json");

const platform = `${process.platform}-${process.arch}`;
const executable = process.platform === "win32" ? "combicode.exe" : "combicode";

function fail(message) {
  console.error(`combicode: ${message}`);
  process.exit(1);
}

function findBinary() {
  const platformPackage = Object.keys(optionalDependencies).find((name) =>
    name.endsWith(`-${platform}`),
  );
  if (!platformPackage) {
    fail(`no prebuilt binary for ${platform}. Install with Cargo: cargo install combicode`);
  }
  try {
    return require.resolve(`${platformPackage}/bin/${executable}`);
  } catch {
    return fail(
      `the optional dependency "${platformPackage}" is not installed. Reinstall without ` +
        "--no-optional/--omit=optional, or install with Cargo: cargo install combicode",
    );
  }
}

const binary = findBinary();
const result = spawnSync(binary, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  fail(`cannot run ${binary}: ${result.error.message}`);
}
if (result.signal) {
  process.kill(process.pid, result.signal);
}
process.exit(result.status ?? 1);
