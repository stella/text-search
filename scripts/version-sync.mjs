#!/usr/bin/env bun

import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { parseArgs } from "node:util";

import { $ } from "bun";

const ROOT = path.resolve(import.meta.dir, "..");
const VERSION_PATTERN =
  /^[0-9]+\.[0-9]+\.[0-9]+(?:-(?:alpha|beta|rc)\.[0-9]+)?$/;

function repoPath(...segments) {
  return path.join(ROOT, ...segments);
}

function readJson(filePath) {
  return JSON.parse(fs.readFileSync(filePath, "utf8"));
}

function writeJson(filePath, value) {
  fs.writeFileSync(filePath, `${JSON.stringify(value, null, 2)}\n`);
}

function readVersion() {
  return fs.readFileSync(repoPath("VERSION"), "utf8").trim();
}

function writeVersion(version) {
  fs.writeFileSync(repoPath("VERSION"), `${version}\n`);
}

const cargoPath = repoPath("Cargo.toml");

function readCargo() {
  const cargo = Bun.TOML.parse(fs.readFileSync(cargoPath, "utf8"));
  if (typeof cargo.workspace?.package?.version !== "string") {
    throw new Error("Cargo.toml has no workspace.package version");
  }
  return cargo;
}

function readCargoLockVersion() {
  const lock = Bun.TOML.parse(fs.readFileSync(repoPath("Cargo.lock"), "utf8"));
  return lock.package.find(({ name }) => name === "stella-text-search-core")
    ?.version;
}

function syncVersion(nextVersion) {
  const rootPath = repoPath("package.json");
  const wasmPath = repoPath("wasm", "package.json");

  const root = readJson(rootPath);
  const wasm = readJson(wasmPath);

  const cargo = readCargo();
  cargo.workspace.package.version = nextVersion;
  const manifest = Bun.TOML.stringify(cargo);
  if (!Bun.deepEquals(cargo, Bun.TOML.parse(manifest))) {
    throw new Error("Cannot serialize Cargo.toml without changing its values");
  }
  writeVersion(nextVersion);
  root.version = nextVersion;
  wasm.version = nextVersion;

  writeJson(rootPath, root);
  writeJson(wasmPath, wasm);
  fs.writeFileSync(cargoPath, manifest);
}

function describeMismatches(expectedVersion) {
  const mismatches = [];
  const rootPath = repoPath("package.json");
  const wasmPath = repoPath("wasm", "package.json");

  const root = readJson(rootPath);
  const wasm = readJson(wasmPath);

  const version = readVersion();
  if (version !== expectedVersion) {
    mismatches.push(`${repoPath("VERSION")}: version=${version}`);
  }
  if (root.version !== expectedVersion) {
    mismatches.push(`${rootPath}: version=${root.version}`);
  }
  if (wasm.version !== expectedVersion) {
    mismatches.push(`${wasmPath}: version=${wasm.version}`);
  }
  const cargoVersion = readCargo().workspace.package.version;
  if (cargoVersion !== expectedVersion) {
    mismatches.push(
      `${repoPath("Cargo.toml")}: workspace.package.version=${cargoVersion}`,
    );
  }
  const cargoLockVersion = readCargoLockVersion();
  if (cargoLockVersion !== expectedVersion) {
    mismatches.push(
      `${repoPath("Cargo.lock")}: package.version=${cargoLockVersion}`,
    );
  }

  return mismatches;
}

async function main() {
  const [command, ...args] = Bun.argv.slice(2);
  if (command !== "sync" && command !== "check" && command !== "changeset") {
    throw new Error(
      "Usage: bun scripts/version-sync.mjs <changeset|sync|check> [--version <semver> | --tag <git-tag>]",
    );
  }
  const { values } = parseArgs({
    args,
    options: { version: { type: "string" }, tag: { type: "string" } },
  });
  if (Object.keys(values).length > (command === "changeset" ? 0 : 1)) {
    throw new Error("Specify a single version source");
  }
  const version =
    command === "changeset"
      ? readJson(repoPath("package.json")).version
      : (values.version ?? values.tag?.replace(/^v/, "") ?? readVersion());
  if (typeof version !== "string" || !VERSION_PATTERN.test(version)) {
    throw new Error(`Invalid release version '${version}'`);
  }
  if (command === "changeset") {
    await $`cargo metadata --locked --no-deps --format-version 1`
      .cwd(ROOT)
      .quiet();
  }
  if (command !== "check") {
    syncVersion(version);
    return;
  }

  const mismatches = describeMismatches(version);
  if (mismatches.length > 0) {
    console.error("Version drift detected:");
    for (const mismatch of mismatches) {
      console.error(`- ${mismatch}`);
    }
    process.exit(1);
  }
}

await main();
