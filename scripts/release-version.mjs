import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const projectRoot = process.cwd();
const tag = process.argv[2];
const tagPattern = /^v((?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*))(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/;
const tagMatch = tag ? tagPattern.exec(tag) : null;

if (!tagMatch) {
  console.error(
    "用法：node scripts/release-version.mjs <vX.Y.Z 或 vX.Y.Z-prerelease>",
  );
  process.exit(1);
}

// Windows MSI rejects non-numeric prerelease suffixes; keep the tag prerelease in the Release channel instead.
const version = tagMatch[1];

function updateJsonVersion(relativePath) {
  const path = join(projectRoot, relativePath);
  const original = readFileSync(path, "utf8");
  const data = JSON.parse(original);

  if (data.version === version) return;

  data.version = version;
  writeFileSync(path, `${JSON.stringify(data, null, 2)}\n`);
}

function updateCargoTomlVersion() {
  const relativePath = "src-tauri/Cargo.toml";
  const path = join(projectRoot, relativePath);
  const original = readFileSync(path, "utf8");
  const eol = original.includes("\r\n") ? "\r\n" : "\n";
  const lines = original.split(/\r?\n/);
  let inPackage = false;
  let replaced = false;

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];

    if (/^\[package\]\s*$/.test(line)) {
      inPackage = true;
      continue;
    }
    if (inPackage && /^\[/.test(line)) {
      inPackage = false;
    }
    if (inPackage && !replaced && /^version\s*=\s*"/.test(line)) {
      lines[index] = `version = "${version}"`;
      replaced = true;
    }
  }

  if (!replaced) {
    throw new Error("src-tauri/Cargo.toml 中找不到 [package] version");
  }

  const next = lines.join(eol);
  if (next !== original) writeFileSync(path, next);
}

function updateCargoLockVersion() {
  const relativePath = "src-tauri/Cargo.lock";
  const path = join(projectRoot, relativePath);
  if (!existsSync(path)) return;

  const original = readFileSync(path, "utf8");
  const pattern = /(\[\[package\]\]\r?\nname = "strmusic"\r?\nversion = ")[^"]+(")/;
  if (!pattern.test(original)) {
    throw new Error("src-tauri/Cargo.lock 中找不到 strmusic 包");
  }
  const next = original.replace(pattern, `$1${version}$2`);
  if (next !== original) writeFileSync(path, next);
}

updateJsonVersion("package.json");
updateJsonVersion("src-tauri/tauri.conf.json");
updateCargoTomlVersion();
updateCargoLockVersion();

process.stdout.write(`${version}\n`);
