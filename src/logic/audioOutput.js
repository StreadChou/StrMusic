export const DEFAULT_MEDIA_DEVICE_ID = "default";

let audioContext = null;
let mediaSource = null;
let sourceAudio = null;
let defaultChannelCount = 2;

function audioContextConstructor() {
  if (typeof window === "undefined") return null;
  return window.AudioContext || window.webkitAudioContext || null;
}

function canSetSinkId(target) {
  return typeof target?.setSinkId === "function";
}

export function audioOutputSelectionSupported() {
  if (typeof navigator === "undefined" || !navigator.mediaDevices?.enumerateDevices) {
    return false;
  }
  return canSetSinkId(globalThis.HTMLMediaElement?.prototype)
    || canSetSinkId(audioContextConstructor()?.prototype);
}

export async function listAudioOutputDevices() {
  if (typeof navigator === "undefined" || !navigator.mediaDevices?.enumerateDevices) {
    return [];
  }
  const devices = await navigator.mediaDevices.enumerateDevices();
  const seen = new Set();
  const outputs = [];
  for (const [index, device] of devices.entries()) {
    if (device.kind !== "audiooutput") continue;
    const deviceId = device.deviceId || DEFAULT_MEDIA_DEVICE_ID;
    if (seen.has(deviceId)) continue;
    seen.add(deviceId);
    const label = device.label?.trim();
    outputs.push({
      deviceId,
      groupId: device.groupId || "",
      label: label || (deviceId === DEFAULT_MEDIA_DEVICE_ID ? "系统默认音频输出" : `音频输出 ${index + 1}`),
      rawLabel: label || "",
    });
  }
  outputs.sort((left, right) => {
    if (left.deviceId === DEFAULT_MEDIA_DEVICE_ID) return -1;
    if (right.deviceId === DEFAULT_MEDIA_DEVICE_ID) return 1;
    return left.label.localeCompare(right.label, "zh-CN");
  });
  return outputs;
}

export function activeAudioOutputSignature(devices, mediaDeviceId) {
  const deviceId = mediaDeviceId || DEFAULT_MEDIA_DEVICE_ID;
  const device = devices.find((item) => item.deviceId === deviceId);
  if (!device) return `missing:${deviceId}`;
  return `${device.deviceId}:${device.groupId}:${device.rawLabel}`;
}

export function ensureAudioGraph(audio) {
  if (!audio) throw new Error("音频播放器尚未初始化");
  if (audioContext) return audioContext;
  const Context = audioContextConstructor();
  if (!Context) throw new Error("当前环境不支持 Web Audio");

  audioContext = new Context({ latencyHint: "playback" });
  defaultChannelCount = Math.max(1, Number(audioContext.destination.channelCount) || 2);
  mediaSource = audioContext.createMediaElementSource(audio);
  mediaSource.connect(audioContext.destination);
  sourceAudio = audio;
  return audioContext;
}

function configureChannelCount(useMaxChannelCount) {
  if (!audioContext) return;
  const destination = audioContext.destination;
  if (useMaxChannelCount) {
    destination.channelCountMode = "max";
    destination.channelCount = Math.max(
      1,
      Number(destination.maxChannelCount) || defaultChannelCount,
    );
    return;
  }
  destination.channelCountMode = "explicit";
  destination.channelCount = defaultChannelCount;
}

async function setSinkId(target, deviceId) {
  if (!canSetSinkId(target)) return false;
  const sinkId = deviceId === DEFAULT_MEDIA_DEVICE_ID ? "" : deviceId;
  if (target.sinkId === sinkId) return true;
  await target.setSinkId(sinkId);
  return true;
}

export async function applyAudioOutputPreferences(audio, preferences = {}) {
  if (!audio) return;
  const mediaDeviceId = String(preferences.mediaDeviceId || DEFAULT_MEDIA_DEVICE_ID);
  const useMaxChannelCount = Boolean(preferences.maxOutputChannelCount);
  const wantsSelectedDevice = mediaDeviceId !== DEFAULT_MEDIA_DEVICE_ID;
  const mediaElementCanSelectDevice = canSetSinkId(audio);
  const contextCanSelectDevice = canSetSinkId(audioContextConstructor()?.prototype);

  if (
    useMaxChannelCount
    || (wantsSelectedDevice && !mediaElementCanSelectDevice && contextCanSelectDevice)
  ) {
    ensureAudioGraph(audio);
  }

  if (sourceAudio && sourceAudio !== audio) {
    throw new Error("音频输出通道已被其他播放器占用");
  }

  configureChannelCount(useMaxChannelCount);

  let sinkApplied = false;
  if (audioContext && canSetSinkId(audioContext)) {
    sinkApplied = await setSinkId(audioContext, mediaDeviceId);
  } else if (mediaElementCanSelectDevice) {
    sinkApplied = await setSinkId(audio, mediaDeviceId);
  }

  if (wantsSelectedDevice && !sinkApplied) {
    throw new Error("当前系统不支持选择音频输出设备");
  }
}

export async function resumeAudioOutput() {
  if (audioContext?.state === "suspended") {
    await audioContext.resume();
  }
}

export function isAdvancedAudioRouteActive() {
  return Boolean(audioContext);
}
