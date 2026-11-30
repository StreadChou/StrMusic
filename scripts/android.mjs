import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  renameSync,
  rmSync,
} from "node:fs";
import { homedir, platform } from "node:os";
import { basename, join, relative, sep } from "node:path";
import { spawn } from "node:child_process";

const projectRoot = process.cwd();
const artifactsDir = join(projectRoot, "artifacts", "android");
const androidOutputsDir = join(
  projectRoot,
  "src-tauri",
  "gen",
  "android",
  "app",
  "build",
  "outputs",
);

const targetClang = {
  "aarch64-linux-android": "aarch64-linux-android24",
  "armv7-linux-androideabi": "armv7a-linux-androideabi24",
  "i686-linux-android": "i686-linux-android24",
  "x86_64-linux-android": "x86_64-linux-android24",
};

function sdkCandidates() {
  const values = [
    process.env.ANDROID_HOME,
    process.env.ANDROID_SDK_ROOT,
    join(homedir(), "Library", "Android", "sdk"),
    join(homedir(), "Android", "Sdk"),
    process.env.LOCALAPPDATA && join(process.env.LOCALAPPDATA, "Android", "Sdk"),
  ];
  return [...new Set(values.filter(Boolean))];
}

function versionParts(value) {
  return value.split(/[.-]/).map((part) => Number.parseInt(part, 10) || 0);
}

function compareVersions(left, right) {
  const leftParts = versionParts(left);
  const rightParts = versionParts(right);
  for (let index = 0; index < Math.max(leftParts.length, rightParts.length); index += 1) {
    const delta = (leftParts[index] || 0) - (rightParts[index] || 0);
    if (delta) return delta;
  }
  return 0;
}

function findNdk() {
  const explicit = [process.env.ANDROID_NDK_HOME, process.env.ANDROID_NDK_ROOT];
  for (const candidate of explicit.filter(Boolean)) {
    if (existsSync(join(candidate, "toolchains", "llvm"))) return candidate;
  }
  for (const sdk of sdkCandidates()) {
    const ndkRoot = join(sdk, "ndk");
    if (!existsSync(ndkRoot)) continue;
    const versions = readdirSync(ndkRoot)
      .filter((name) => existsSync(join(ndkRoot, name, "toolchains", "llvm")))
      .sort(compareVersions);
    if (versions.length) return join(ndkRoot, versions.at(-1));
  }
  return null;
}

function hostTag() {
  if (platform() === "darwin") return "darwin-x86_64";
  if (platform() === "win32") return "windows-x86_64";
  if (platform() === "linux") return "linux-x86_64";
  throw new Error(`不支持的 Android NDK 宿主平台：${platform()}`);
}

function isAndroidPackage(name) {
  return /\.(?:apk|aab)$/i.test(name);
}

function rootAndroidPackages() {
  return readdirSync(projectRoot, { withFileTypes: true })
    .filter((entry) => entry.isFile() && isAndroidPackage(entry.name))
    .map((entry) => entry.name);
}

function findAndroidPackages(directory) {
  if (!existsSync(directory)) return [];

  const packages = [];
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) {
      packages.push(...findAndroidPackages(path));
    } else if (entry.isFile() && isAndroidPackage(entry.name)) {
      packages.push(path);
    }
  }
  return packages;
}

function collectAndroidPackages(preexistingRootPackages, buildArgs) {
  mkdirSync(artifactsDir, { recursive: true });

  const generatedRootPackages = rootAndroidPackages().filter(
    (name) => !preexistingRootPackages.has(name),
  );
  const collected = [];

  for (const name of generatedRootPackages) {
    const source = join(projectRoot, name);
    const destination = join(artifactsDir, name);
    rmSync(destination, { force: true });
    renameSync(source, destination);
    collected.push(destination);
  }

  if (!collected.length) {
    const debug = buildArgs.includes("--debug") || buildArgs.includes("-d");
    const wantsApk = buildArgs.includes("--apk") || !buildArgs.includes("--aab");
    const wantsAab = buildArgs.includes("--aab") || !buildArgs.includes("--apk");
    const variant = debug ? "debug" : "release";
    const gradlePackages = findAndroidPackages(androidOutputsDir).filter((path) => {
      const parts = relative(androidOutputsDir, path).split(sep);
      if (!parts.includes(variant)) return false;
      if (path.toLowerCase().endsWith(".apk")) return wantsApk;
      return wantsAab;
    });

    for (const source of gradlePackages) {
      const destination = join(artifactsDir, basename(source));
      rmSync(destination, { force: true });
      copyFileSync(source, destination);
      collected.push(destination);
    }
  }

  if (collected.length) {
    console.log("\nAndroid 构建产物已收集到：");
    for (const path of collected) console.log(`  ${path}`);
  } else {
    console.warn(
      `\n未找到新生成的 APK/AAB，请检查 Tauri 或 Gradle 的构建输出：${androidOutputsDir}`,
    );
  }
}

const ndk = findNdk();
if (!ndk) {
  console.error(
    "找不到 Android NDK。请设置 ANDROID_NDK_HOME，或先通过 Android Studio 安装 NDK。",
  );
  process.exit(1);
}

const sysroot = join(ndk, "toolchains", "llvm", "prebuilt", hostTag(), "sysroot");
if (!existsSync(sysroot)) {
  console.error(`Android NDK sysroot 不存在：${sysroot}`);
  process.exit(1);
}

const env = { ...process.env };
for (const [target, clangTarget] of Object.entries(targetClang)) {
  const clangArgs = `--target=${clangTarget} --sysroot=${sysroot}`;
  env[`BINDGEN_EXTRA_CLANG_ARGS_${target}`] = clangArgs;
  env[`BINDGEN_EXTRA_CLANG_ARGS_${target.replaceAll("-", "_")}`] = clangArgs;
}

const preexistingRootPackages = new Set(rootAndroidPackages());
const args = ["exec", "tauri", "android", ...process.argv.slice(2)];
const child = spawn("pnpm", args, {
  env,
  stdio: "inherit",
  shell: platform() === "win32",
});

child.on("error", (error) => {
  console.error(`无法启动 Tauri Android 命令：${error.message}`);
  process.exit(1);
});
child.on("exit", (code, signal) => {
  if (signal) process.kill(process.pid, signal);
  const isHelp = process.argv.includes("--help") || process.argv.includes("-h");
  if (code === 0 && process.argv[2] === "build" && !isHelp) {
    try {
      collectAndroidPackages(preexistingRootPackages, process.argv.slice(2));
    } catch (error) {
      console.error(`收集 Android 构建产物失败：${error.message}`);
      process.exit(1);
    }
  }
  process.exit(code ?? 0);
});
