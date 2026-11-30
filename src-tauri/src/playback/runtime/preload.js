(() => {
  "use strict";

  const nativeCall = globalThis.__strmusic_native_call__;
  const nativeZlib = globalThis.__strmusic_native_zlib__;
  const nativeAes = globalThis.__strmusic_native_aes__;
  const nativeRsa = globalThis.__strmusic_native_rsa__;
  const source = globalThis.__strmusicSourceInfo || {};
  const runtimeEnv = globalThis.__strmusicEnv === "mobile" ? "mobile" : "desktop";
  delete globalThis.__strmusic_native_call__;
  delete globalThis.__strmusic_native_zlib__;
  delete globalThis.__strmusic_native_aes__;
  delete globalThis.__strmusic_native_rsa__;
  delete globalThis.__strmusicSourceInfo;
  delete globalThis.__strmusicEnv;

  if (typeof nativeCall !== "function") {
    throw new Error("音乐源原生桥不可用");
  }

  const MAX_NATIVE_PAYLOAD_LENGTH = 2 * 1024 * 1024;
  const MAX_ACTIVE_TIMERS = 512;
  const MAX_PENDING_HTTP_REQUESTS = 32;
  const MINIMUM_NETWORK_TIMER_MS = 25_000;
  const EVENT_NAMES = Object.freeze({
    request: "request",
    inited: "inited",
    updateAlert: "updateAlert",
  });

  const httpRequests = new Map();
  const timers = new Map();
  let httpSequence = 0;
  let timerSequence = 0;
  let inited = false;
  let requestHandler = null;

  function errorMessage(reason) {
    if (typeof reason === "string") return reason;
    if (reason instanceof Error) return reason.message;
    try {
      return JSON.stringify(reason);
    } catch {
      return String(reason);
    }
  }

  function callNative(action, data) {
    const payload = JSON.stringify(data);
    if (payload.length > MAX_NATIVE_PAYLOAD_LENGTH) {
      throw new Error("音乐源原生调用内容过大");
    }
    nativeCall(action, payload);
  }

  function reportFailure(reason) {
    try {
      callNative("failed", {
        message: errorMessage(reason).slice(0, 500),
      });
    } catch {
      // The native runtime is already gone.
    }
  }

  function stringToBytes(value) {
    const bytes = [];
    for (let index = 0; index < value.length; index += 1) {
      let codePoint = value.charCodeAt(index);
      if (codePoint >= 0xd800 && codePoint <= 0xdbff) {
        const next = value.charCodeAt(index + 1);
        if (next >= 0xdc00 && next <= 0xdfff) {
          codePoint = ((codePoint - 0xd800) << 10) + (next - 0xdc00) + 0x10000;
          index += 1;
        } else {
          codePoint = 0xfffd;
        }
      } else if (codePoint >= 0xdc00 && codePoint <= 0xdfff) {
        codePoint = 0xfffd;
      }
      if (codePoint < 0x80) {
        bytes.push(codePoint);
      } else if (codePoint < 0x800) {
        bytes.push(0xc0 | (codePoint >> 6), 0x80 | (codePoint & 0x3f));
      } else if (codePoint < 0x10000) {
        bytes.push(
          0xe0 | (codePoint >> 12),
          0x80 | ((codePoint >> 6) & 0x3f),
          0x80 | (codePoint & 0x3f),
        );
      } else {
        bytes.push(
          0xf0 | (codePoint >> 18),
          0x80 | ((codePoint >> 12) & 0x3f),
          0x80 | ((codePoint >> 6) & 0x3f),
          0x80 | (codePoint & 0x3f),
        );
      }
    }
    return bytes;
  }

  function bytesToString(bytes) {
    let result = "";
    for (let index = 0; index < bytes.length; ) {
      const first = bytes[index++];
      if (first < 0x80) {
        result += String.fromCharCode(first);
        continue;
      }
      let codePoint;
      let remaining;
      if ((first & 0xe0) === 0xc0) {
        codePoint = first & 0x1f;
        remaining = 1;
      } else if ((first & 0xf0) === 0xe0) {
        codePoint = first & 0x0f;
        remaining = 2;
      } else if ((first & 0xf8) === 0xf0) {
        codePoint = first & 0x07;
        remaining = 3;
      } else {
        result += "\ufffd";
        continue;
      }
      if (index + remaining > bytes.length) {
        result += "\ufffd";
        break;
      }
      let valid = true;
      for (let offset = 0; offset < remaining; offset += 1) {
        const next = bytes[index + offset];
        if ((next & 0xc0) !== 0x80) {
          valid = false;
          break;
        }
        codePoint = (codePoint << 6) | (next & 0x3f);
      }
      if (!valid) {
        result += "\ufffd";
        index += 1;
        continue;
      }
      index += remaining;
      if (codePoint <= 0xffff) {
        result += String.fromCharCode(codePoint);
      } else {
        const adjusted = codePoint - 0x10000;
        result += String.fromCharCode(
          0xd800 + (adjusted >> 10),
          0xdc00 + (adjusted & 0x3ff),
        );
      }
    }
    return result;
  }

  class TextEncoder {
    get encoding() {
      return "utf-8";
    }

    encode(value = "") {
      return new Uint8Array(stringToBytes(String(value)));
    }
  }

  class TextDecoder {
    constructor(label = "utf-8") {
      const normalized = String(label).toLowerCase();
      if (normalized !== "utf-8" && normalized !== "utf8") {
        throw new RangeError(`Unsupported encoding: ${label}`);
      }
    }

    get encoding() {
      return "utf-8";
    }

    decode(input = new Uint8Array()) {
      if (input instanceof ArrayBuffer) {
        return bytesToString(new Uint8Array(input));
      }
      if (ArrayBuffer.isView(input)) {
        return bytesToString(
          new Uint8Array(input.buffer, input.byteOffset, input.byteLength),
        );
      }
      return bytesToString(new Uint8Array(input));
    }
  }

  const BASE64_ALPHABET =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  const BASE64_LOOKUP = Object.create(null);
  for (let index = 0; index < BASE64_ALPHABET.length; index += 1) {
    BASE64_LOOKUP[BASE64_ALPHABET[index]] = index;
  }

  function btoa(value) {
    const input = String(value);
    let output = "";
    for (let index = 0; index < input.length; index += 3) {
      const first = input.charCodeAt(index) & 0xff;
      const second = index + 1 < input.length
        ? String.fromCharCode(input.charCodeAt(index + 1)).charCodeAt(0) & 0xff
        : NaN;
      const third = index + 2 < input.length
        ? String.fromCharCode(input.charCodeAt(index + 2)).charCodeAt(0) & 0xff
        : NaN;
      output += BASE64_ALPHABET.charAt(first >> 2);
      if (Number.isNaN(second)) {
        output += BASE64_ALPHABET.charAt((first & 0x03) << 4);
        output += "==";
      } else {
        output += BASE64_ALPHABET.charAt(((first & 0x03) << 4) | (second >> 4));
        if (Number.isNaN(third)) {
          output += BASE64_ALPHABET.charAt((second & 0x0f) << 2);
          output += "=";
        } else {
          output += BASE64_ALPHABET.charAt(
            ((second & 0x0f) << 2) | (third >> 6),
          );
          output += BASE64_ALPHABET.charAt(third & 0x3f);
        }
      }
    }
    return output;
  }

  function atob(value) {
    const input = String(value).replace(/\s+/g, "");
    if (input.length % 4 === 1) throw new Error("无效的 Base64 字符串");
    let output = "";
    for (let index = 0; index < input.length; index += 4) {
      const first = BASE64_LOOKUP[input[index]];
      const second = BASE64_LOOKUP[input[index + 1]];
      const third = input[index + 2] === "=" || input[index + 2] == null
        ? null
        : BASE64_LOOKUP[input[index + 2]];
      const fourth = input[index + 3] === "=" || input[index + 3] == null
        ? null
        : BASE64_LOOKUP[input[index + 3]];
      if (
        first == null ||
        second == null ||
        (third == null && fourth != null) ||
        (third != null && third < 0) ||
        (fourth != null && fourth < 0)
      ) {
        throw new Error("无效的 Base64 字符串");
      }
      output += String.fromCharCode((first << 2) | (second >> 4));
      if (third != null) {
        output += String.fromCharCode(((second & 0x0f) << 4) | (third >> 2));
      }
      if (fourth != null) {
        output += String.fromCharCode(((third & 0x03) << 6) | fourth);
      }
    }
    return output;
  }

  class LxBuffer extends Uint8Array {
    static from(value, encoding = "utf8", offset = 0, length) {
      if (typeof value === "string") return fromString(value, encoding);
      if (value instanceof LxBuffer) return new LxBuffer(value);
      if (value instanceof ArrayBuffer) {
        return new LxBuffer(new Uint8Array(value, offset, length));
      }
      if (ArrayBuffer.isView(value)) {
        return new LxBuffer(
          new Uint8Array(value.buffer, value.byteOffset, value.byteLength),
        );
      }
      if (Array.isArray(value)) return new LxBuffer(value);
      if (typeof value === "number") return new LxBuffer(value);
      throw new TypeError("不支持的 Buffer 输入");
    }

    static alloc(size, fill = 0) {
      const buffer = new LxBuffer(size);
      if (fill !== 0) buffer.fill(typeof fill === "number" ? fill : 0);
      return buffer;
    }

    static concat(buffers, totalLength) {
      const size = totalLength ??
        buffers.reduce((sum, buffer) => sum + LxBuffer.from(buffer).length, 0);
      const result = new LxBuffer(size);
      let offset = 0;
      for (const buffer of buffers) {
        const bytes = LxBuffer.from(buffer);
        result.set(bytes.subarray(0, Math.max(0, size - offset)), offset);
        offset += bytes.length;
        if (offset >= size) break;
      }
      return result;
    }

    static isBuffer(value) {
      return value instanceof LxBuffer;
    }

    toString(encoding = "utf8", start = 0, end = this.length) {
      const bytes = this.subarray(
        Math.max(0, start),
        Math.max(0, Math.min(this.length, end)),
      );
      const normalized = String(encoding).toLowerCase();
      if (normalized === "hex") {
        return Array.from(bytes, (byte) =>
          byte.toString(16).padStart(2, "0"),
        ).join("");
      }
      if (normalized === "base64") return bytesToBase64(bytes);
      if (normalized === "binary" || normalized === "latin1") {
        return Array.from(bytes, (byte) => String.fromCharCode(byte)).join("");
      }
      if (normalized === "utf16le" || normalized === "ucs2") {
        let value = "";
        for (let index = 0; index + 1 < bytes.length; index += 2) {
          value += String.fromCharCode(bytes[index] | (bytes[index + 1] << 8));
        }
        return value;
      }
      if (normalized === "ascii") {
        return Array.from(bytes, (byte) =>
          String.fromCharCode(byte & 0x7f),
        ).join("");
      }
      return bytesToString(bytes);
    }
  }

  function fromString(value, encoding) {
    const normalized = String(encoding).toLowerCase();
    if (normalized === "base64") return fromBase64(value);
    if (normalized === "hex") {
      if (value.length % 2 !== 0) throw new Error("无效的十六进制字符串");
      const result = new LxBuffer(value.length / 2);
      for (let index = 0; index < result.length; index += 1) {
        const byte = Number.parseInt(value.slice(index * 2, index * 2 + 2), 16);
        if (!Number.isFinite(byte)) throw new Error("无效的十六进制字符串");
        result[index] = byte;
      }
      return result;
    }
    if (normalized === "binary" || normalized === "latin1") {
      return new LxBuffer(
        Array.from(value, (character) => character.charCodeAt(0) & 0xff),
      );
    }
    if (normalized === "utf16le" || normalized === "ucs2") {
      const result = new LxBuffer(value.length * 2);
      for (let index = 0; index < value.length; index += 1) {
        const code = value.charCodeAt(index);
        result[index * 2] = code & 0xff;
        result[index * 2 + 1] = code >> 8;
      }
      return result;
    }
    return new LxBuffer(stringToBytes(value));
  }

  function fromBase64(value) {
    return new LxBuffer(
      Array.from(atob(String(value)), (character) =>
        character.charCodeAt(0),
      ),
    );
  }

  function bytesToBase64(bytes) {
    return btoa(
      Array.from(LxBuffer.from(bytes), (byte) => String.fromCharCode(byte)).join(
        "",
      ),
    );
  }

  function cryptoInputToBase64(value) {
    return bytesToBase64(LxBuffer.from(value));
  }

  function md5(value) {
    const input = LxBuffer.from(String(value), "utf8");
    const bitLength = input.length * 8;
    const totalLength = (((input.length + 8) >>> 6) + 1) * 64;
    const bytes = new Uint8Array(totalLength);
    bytes.set(input);
    bytes[input.length] = 0x80;
    const view = new DataView(bytes.buffer);
    view.setUint32(totalLength - 8, bitLength >>> 0, true);
    view.setUint32(totalLength - 4, Math.floor(bitLength / 0x100000000), true);

    let a0 = 0x67452301;
    let b0 = 0xefcdab89;
    let c0 = 0x98badcfe;
    let d0 = 0x10325476;
    const shifts = [
      7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
      5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
      4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
      6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const constants = Array.from({ length: 64 }, (_, index) =>
      Math.floor(Math.abs(Math.sin(index + 1)) * 0x100000000) >>> 0,
    );
    const rotate = (number, amount) =>
      ((number << amount) | (number >>> (32 - amount))) >>> 0;

    for (let offset = 0; offset < bytes.length; offset += 64) {
      const words = Array.from({ length: 16 }, (_, index) =>
        view.getUint32(offset + index * 4, true),
      );
      let a = a0;
      let b = b0;
      let c = c0;
      let d = d0;
      for (let index = 0; index < 64; index += 1) {
        let f;
        let g;
        if (index < 16) {
          f = (b & c) | (~b & d);
          g = index;
        } else if (index < 32) {
          f = (d & b) | (~d & c);
          g = (5 * index + 1) % 16;
        } else if (index < 48) {
          f = b ^ c ^ d;
          g = (3 * index + 5) % 16;
        } else {
          f = c ^ (b | ~d);
          g = (7 * index) % 16;
        }
        const next = d;
        d = c;
        c = b;
        b =
          (b +
            rotate(
              (a + f + constants[index] + words[g]) >>> 0,
              shifts[index],
            )) >>>
          0;
        a = next;
      }
      a0 = (a0 + a) >>> 0;
      b0 = (b0 + b) >>> 0;
      c0 = (c0 + c) >>> 0;
      d0 = (d0 + d) >>> 0;
    }

    return [a0, b0, c0, d0]
      .flatMap((number) =>
        Array.from({ length: 4 }, (_, index) =>
          (number >>> (index * 8)) & 0xff,
        ),
      )
      .map((byte) => byte.toString(16).padStart(2, "0"))
      .join("");
  }

  function setTimer(callback, delay, args, repeat) {
    if (typeof callback !== "function") {
      throw new TypeError("timer callback 必须是函数");
    }
    if (timers.size >= MAX_ACTIVE_TIMERS) {
      throw new Error("音乐源活动计时器过多");
    }
    const milliseconds = Math.max(0, Number(delay) || 0);
    const adjusted = repeat
      ? milliseconds
      : milliseconds >= 5_000 && milliseconds < MINIMUM_NETWORK_TIMER_MS
        ? MINIMUM_NETWORK_TIMER_MS
        : milliseconds;
    timerSequence += 1;
    const id = timerSequence;
    timers.set(id, {
      callback,
      args,
      delay: adjusted,
      repeat,
    });
    callNative("timer", { id, delay: adjusted });
    return id;
  }

  function clearTimer(id) {
    if (!timers.has(id)) return;
    timers.delete(id);
    callNative("timer.clear", { id });
  }

  function fireTimer(id) {
    const timer = timers.get(id);
    if (!timer) return;
    if (timer.repeat) {
      callNative("timer", { id, delay: timer.delay });
    } else {
      timers.delete(id);
    }
    try {
      timer.callback(...timer.args);
    } catch (error) {
      reportFailure(error);
    }
  }

  function setTimeout(callback, delay = 0, ...args) {
    return setTimer(callback, delay, args, false);
  }

  function setInterval(callback, delay = 0, ...args) {
    return setTimer(callback, delay, args, true);
  }

  function clearTimeout(id) {
    clearTimer(id);
  }

  function clearInterval(id) {
    clearTimer(id);
  }

  function queueMicrotask(callback) {
    if (typeof callback !== "function") {
      throw new TypeError("queueMicrotask callback 必须是函数");
    }
    Promise.resolve().then(callback);
  }

  function setImmediate(callback, ...args) {
    return setTimeout(callback, 0, ...args);
  }

  function clearImmediate(id) {
    clearTimeout(id);
  }

  function sendHttpRequest(url, options, callback) {
    if (httpRequests.size >= MAX_PENDING_HTTP_REQUESTS) {
      queueMicrotask(() => {
        try {
          callback(new Error("音乐源并发网络请求过多"), null, null);
        } catch (error) {
          reportFailure(error);
        }
      });
      return () => {};
    }
    httpSequence += 1;
    const requestId = `http-${Date.now().toString(36)}-${httpSequence.toString(36)}`;
    const request = {
      callback,
      cancelled: false,
      binary: options.binary === true,
    };
    httpRequests.set(requestId, request);
    try {
      callNative("http", {
        requestId,
        url,
        options: {
          method: options.method,
          headers: options.headers,
          body: options.body,
          form: options.form,
          formData: options.formData,
          binary: options.binary === true,
          timeout: options.timeout,
        },
      });
    } catch (error) {
      httpRequests.delete(requestId);
      queueMicrotask(() => callback(error, null, null));
      return () => {};
    }
    return () => {
      if (request.cancelled) return;
      request.cancelled = true;
      httpRequests.delete(requestId);
      try {
        callNative("http.cancel", { requestId });
      } catch {
        // The native runtime is already gone.
      }
    };
  }

  function handleHttpResponse(payload) {
    const requestId = payload?.requestId;
    if (typeof requestId !== "string") return;
    const request = httpRequests.get(requestId);
    if (!request) return;
    httpRequests.delete(requestId);
    if (payload.error != null) {
      try {
        request.callback(new Error(String(payload.error)), null, null);
      } catch (error) {
        reportFailure(error);
      }
      return;
    }
    const response = payload.response;
    if (!response || typeof response !== "object") {
      try {
        request.callback(new Error("音乐源网络响应无效"), null, null);
      } catch (error) {
        reportFailure(error);
      }
      return;
    }
    let body;
    if (request.binary) {
      body = LxBuffer.from(response.dataBase64 || "", "base64");
    } else {
      body = response.raw;
      try {
        body = JSON.parse(response.raw);
      } catch {
        // Plain text, JSONP and media URL responses stay as text.
      }
    }
    response.body = body;
    try {
      request.callback(null, response, body);
    } catch (error) {
      reportFailure(error);
    }
  }

  function respond(requestId, status, url, message) {
    try {
      callNative("response", {
        requestId,
        status,
        url: status ? url : undefined,
        message: status ? undefined : message,
      });
    } catch {
      // The runtime is closing; there is nowhere left to deliver the result.
    }
  }

  async function dispatchRequest(payload) {
    const requestId = payload?.requestId;
    if (typeof requestId !== "string" || !requestId) return;
    if (payload.action !== "musicUrl") {
      respond(requestId, false, null, "不支持的音乐源请求类型");
      return;
    }
    if (typeof requestHandler !== "function") {
      respond(requestId, false, null, "音乐源未注册 request 事件");
      return;
    }
    try {
      const url = await requestHandler({
        source: payload.source,
        action: payload.action,
        info: payload.info,
      });
      if (
        typeof url !== "string" ||
        url.length > 2048 ||
        !/^https?:\/\//i.test(url)
      ) {
        throw new Error("音乐源没有返回有效的 HTTP(S) 播放地址");
      }
      respond(requestId, true, url, null);
    } catch (error) {
      respond(requestId, false, null, errorMessage(error));
    }
  }

  function logToNative(level, args) {
    let message;
    try {
      message = args
        .map((value) => {
          if (typeof value === "string") return value;
          try {
            return JSON.stringify(value);
          } catch {
            return String(value);
          }
        })
        .join(" ");
    } catch {
      message = "音乐源日志无法序列化";
    }
    try {
      callNative("log", {
        level,
        message: message.slice(0, 2000),
      });
    } catch {
      // Logging must never break a source.
    }
  }

  const console = Object.freeze({
    log: (...args) => logToNative("log", args),
    info: (...args) => logToNative("info", args),
    debug: (...args) => logToNative("debug", args),
    warn: (...args) => logToNative("warn", args),
    error: (...args) => logToNative("error", args),
    trace: (...args) => logToNative("trace", args),
    dir: (...args) => logToNative("log", args),
    table: (...args) => logToNative("log", args),
    group: (...args) => logToNative("log", args),
    groupCollapsed: (...args) => logToNative("log", args),
    groupEnd: () => {},
    time: () => {},
    timeLog: () => {},
    timeEnd: () => {},
    assert: (condition, ...args) => {
      if (!condition) logToNative("error", ["Assertion failed", ...args]);
    },
  });

  function randomBytes(size) {
    const length = Math.max(0, Number(size) || 0);
    const bytes = new LxBuffer(length);
    for (let index = 0; index < length; index += 1) {
      bytes[index] = Math.floor(Math.random() * 256);
    }
    return bytes;
  }

  const crypto = Object.freeze({
    getRandomValues(array) {
      if (!ArrayBuffer.isView(array)) {
        throw new TypeError("getRandomValues 需要 TypedArray");
      }
      const bytes = new Uint8Array(array.buffer, array.byteOffset, array.byteLength);
      for (let index = 0; index < bytes.length; index += 1) {
        bytes[index] = Math.floor(Math.random() * 256);
      }
      return array;
    },
    randomUUID() {
      const bytes = randomBytes(16);
      bytes[6] = (bytes[6] & 0x0f) | 0x40;
      bytes[8] = (bytes[8] & 0x3f) | 0x80;
      const hex = bytes.toString("hex");
      return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
    },
  });

  function transformZlib(buffer, mode) {
    if (typeof nativeZlib !== "function") {
      return Promise.reject(new Error("当前音乐源运行时不支持 zlib"));
    }
    try {
      const input = bytesToBase64(LxBuffer.from(buffer));
      return Promise.resolve(LxBuffer.from(nativeZlib(mode, input), "base64"));
    } catch (error) {
      return Promise.reject(error);
    }
  }

  const utils = Object.freeze({
    buffer: Object.freeze({
      from: (...args) => LxBuffer.from(...args),
      bufToString: (buffer, format) => LxBuffer.from(buffer).toString(format),
    }),
    crypto: Object.freeze({
      md5,
      randomBytes,
      aesEncrypt(buffer, mode, key, iv = "") {
        if (typeof nativeAes !== "function") {
          throw new Error("当前音乐源运行时不支持 AES 加密");
        }
        const encrypted = nativeAes(
          String(mode),
          cryptoInputToBase64(buffer),
          cryptoInputToBase64(key),
          cryptoInputToBase64(iv),
        );
        return LxBuffer.from(encrypted, "base64");
      },
      rsaEncrypt(buffer, key) {
        if (typeof nativeRsa !== "function") {
          throw new Error("当前音乐源运行时不支持 RSA 加密");
        }
        if (typeof key !== "string") throw new Error("RSA 公钥必须是字符串");
        const normalizedKey = key
          .replace(/-----(?:BEGIN|END) (?:RSA )?PUBLIC KEY-----/g, "")
          .replace(/\s+/g, "");
        const encrypted = nativeRsa(
          cryptoInputToBase64(buffer),
          normalizedKey,
        );
        return LxBuffer.from(encrypted, "base64");
      },
    }),
    zlib: Object.freeze({
      inflate: (buffer) => transformZlib(buffer, "decompress"),
      deflate: (buffer) => transformZlib(buffer, "compress"),
    }),
  });

  const lx = {
    EVENT_NAMES,
    version: "2.0.0",
    env: runtimeEnv,
    currentScriptInfo: {
      id: source.id,
      name: source.name,
      description: source.description,
      author: source.author,
      version: source.version,
      homepage: source.homepage,
      rawScript: "",
    },
    request(url, options = {}, callback) {
      if (typeof callback !== "function") {
        throw new TypeError("request callback 必须是函数");
      }
      if (typeof url !== "string" || !/^https?:\/\//i.test(url)) {
        throw new TypeError("request url 必须是 HTTP(S) 地址");
      }
      if (!options || typeof options !== "object") options = {};
      return sendHttpRequest(
        url,
        {
          method: options.method,
          headers: options.headers,
          body: options.body,
          form: options.form,
          formData: options.formData,
          binary: options.binary === true,
          timeout: options.timeout,
        },
        callback,
      );
    },
    on(eventName, handler) {
      if (eventName !== EVENT_NAMES.request) {
        return Promise.reject(
          new Error(`不支持的音乐源事件：${String(eventName)}`),
        );
      }
      if (typeof handler !== "function") {
        return Promise.reject(new TypeError("事件处理器必须是函数"));
      }
      requestHandler = handler;
      return Promise.resolve();
    },
    send(eventName, data) {
      if (eventName === EVENT_NAMES.inited) {
        if (inited) {
          return Promise.reject(new Error("音乐源已经初始化"));
        }
        inited = true;
        const payload = data && typeof data === "object" ? data : {};
        try {
          callNative("init", {
            status: payload.status !== false,
            message:
              typeof payload.message === "string" ? payload.message : undefined,
            sources:
              payload.sources && typeof payload.sources === "object"
                ? payload.sources
                : undefined,
          });
        } catch (error) {
          reportFailure(error);
          return Promise.reject(error);
        }
        return Promise.resolve();
      }
      if (eventName === EVENT_NAMES.updateAlert) {
        try {
          callNative("updateAlert", {
            log: typeof data?.log === "string" ? data.log.slice(0, 1024) : "",
            updateUrl:
              typeof data?.updateUrl === "string" ? data.updateUrl : undefined,
          });
        } catch {
          // Update alerts are non-critical.
        }
        return Promise.resolve();
      }
      return Promise.reject(
        new Error(`不支持的音乐源事件：${String(eventName)}`),
      );
    },
    utils,
  };

  function defineHidden(name, value) {
    Object.defineProperty(globalThis, name, {
      configurable: false,
      enumerable: false,
      writable: false,
      value,
    });
  }

  defineHidden("__strmusicDispatchRequest", (payload) => {
    void dispatchRequest(payload);
  });
  defineHidden("__strmusicHandleHttpResponse", handleHttpResponse);
  defineHidden("__strmusicFireTimer", fireTimer);
  defineHidden("lx", Object.freeze(lx));
  defineHidden("console", console);
  defineHidden("crypto", crypto);
  defineHidden("TextEncoder", TextEncoder);
  defineHidden("TextDecoder", TextDecoder);
  defineHidden("setTimeout", setTimeout);
  defineHidden("clearTimeout", clearTimeout);
  defineHidden("setInterval", setInterval);
  defineHidden("clearInterval", clearInterval);
  defineHidden("setImmediate", setImmediate);
  defineHidden("clearImmediate", clearImmediate);
  defineHidden("queueMicrotask", queueMicrotask);
  defineHidden("atob", atob);
  defineHidden("btoa", btoa);
})();
