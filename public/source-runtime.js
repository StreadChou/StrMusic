(() => {
  "use strict";

  const invoke = window.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    throw new Error("Tauri IPC 不可用");
  }

  const EVENT_NAMES = Object.freeze({
    request: "request",
    inited: "inited",
    updateAlert: "updateAlert",
  });
  const eventHandlers = Object.create(null);
  const pendingRequests = new Set();
  let requestSequence = 0;
  let inited = false;

  // Some LX scripts abort slow public resolvers after a hard-coded short timeout.
  // Keep request-like timers alive long enough for the Rust network proxy to answer.
  const nativeSetTimeout = window.setTimeout.bind(window);
  const minimumNetworkTimerMs = 25_000;
  window.setTimeout = (handler, delay, ...args) => {
    const milliseconds = Number(delay);
    const effectiveDelay =
      milliseconds >= 5_000 && milliseconds < minimumNetworkTimerMs
        ? minimumNetworkTimerMs
        : delay;
    return nativeSetTimeout(handler, effectiveDelay, ...args);
  };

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
      const size =
        totalLength ??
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
      return new TextDecoder("utf-8").decode(bytes);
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
    return new LxBuffer(new TextEncoder().encode(value));
  }

  function fromBase64(value) {
    const binary = atob(String(value).replace(/\s+/g, ""));
    return new LxBuffer(
      Array.from(binary, (character) => character.charCodeAt(0)),
    );
  }

  function bytesToBase64(bytes) {
    let binary = "";
    const chunkSize = 0x8000;
    for (let offset = 0; offset < bytes.length; offset += chunkSize) {
      binary += String.fromCharCode(...bytes.subarray(offset, offset + chunkSize));
    }
    return btoa(binary);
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
    const rotate = (value, amount) =>
      ((value << amount) | (value >>> (32 - amount))) >>> 0;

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
      .flatMap((value) =>
        Array.from({ length: 4 }, (_, index) =>
          (value >>> (index * 8)) & 0xff,
        ),
      )
      .map((byte) => byte.toString(16).padStart(2, "0"))
      .join("");
  }

  async function transformZlib(buffer, format, mode) {
    const Stream = mode === "compress" ? CompressionStream : DecompressionStream;
    if (typeof Stream !== "function") {
      throw new Error(`当前 WebView 不支持 ${format} ${mode}`);
    }
    const bytes = LxBuffer.from(buffer);
    const stream = new Blob([bytes]).stream().pipeThrough(new Stream(format));
    const result = await new Response(stream).arrayBuffer();
    return new LxBuffer(result);
  }

  const utils = {
    buffer: {
      from: (...args) => LxBuffer.from(...args),
      bufToString: (buffer, format) => LxBuffer.from(buffer).toString(format),
    },
    crypto: {
      md5,
      randomBytes(size) {
        const length = Math.max(0, Number(size) || 0);
        const bytes = new LxBuffer(length);
        crypto.getRandomValues(bytes);
        return bytes;
      },
      aesEncrypt() {
        throw new Error("当前音乐源运行时不支持 AES 加密");
      },
      rsaEncrypt() {
        throw new Error("当前音乐源运行时不支持 RSA 加密");
      },
    },
    zlib: {
      inflate: (buffer) => transformZlib(buffer, "deflate", "decompress"),
      deflate: (buffer) => transformZlib(buffer, "deflate", "compress"),
    },
  };

  function errorMessage(reason) {
    if (typeof reason === "string") return reason;
    if (reason instanceof Error) return reason.message;
    try {
      return JSON.stringify(reason);
    } catch {
      return String(reason);
    }
  }

  function reportFailure(reason) {
    const message = errorMessage(reason).slice(0, 500);
    void invoke("source_runtime_failed", { request: { message } }).catch(() => {});
  }

  function createLx(source) {
    const lx = {
      EVENT_NAMES,
      version: "2.0.0",
      env: "desktop",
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
        if (!options || typeof options !== "object") options = {};
        if (options.formData) {
          queueMicrotask(() =>
            callback(new Error("当前版本暂不支持 formData 请求"), null, null),
          );
          return () => {};
        }
        const requestId = `http-${Date.now().toString(36)}-${(requestSequence += 1).toString(36)}`;
        let cancelled = false;
        pendingRequests.add(requestId);
        void invoke("source_runtime_http", {
          request: {
            requestId,
            url,
            options: {
              method: options.method,
              headers: options.headers,
              body: options.body,
              form: options.form,
              timeout: options.timeout,
            },
          },
        })
          .then((response) => {
            if (cancelled) return;
            pendingRequests.delete(requestId);
            let body = response.raw;
            try {
              body = JSON.parse(response.raw);
            } catch {
              // Some music APIs return plain text or a bare media URL.
            }
            response.body = body;
            try {
              callback(null, response, body);
            } catch (error) {
              reportFailure(error);
            }
          })
          .catch((error) => {
            if (cancelled) return;
            pendingRequests.delete(requestId);
            try {
              callback(error, null, null);
            } catch (callbackError) {
              reportFailure(callbackError);
            }
          });
        return () => {
          cancelled = true;
          pendingRequests.delete(requestId);
        };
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
        eventHandlers.request = handler;
        return Promise.resolve();
      },
      send(eventName, data) {
        if (eventName === EVENT_NAMES.inited) {
          if (inited) {
            return Promise.reject(new Error("音乐源已经初始化"));
          }
          inited = true;
          const payload = data && typeof data === "object" ? data : {};
          return invoke("source_runtime_inited", {
            request: {
              status: payload.status !== false,
              message:
                typeof payload.message === "string" ? payload.message : undefined,
              sources:
                payload.sources && typeof payload.sources === "object"
                  ? payload.sources
                  : undefined,
            },
          }).catch((error) => {
            reportFailure(error);
            throw error;
          });
        }
        if (eventName === EVENT_NAMES.updateAlert) {
          if (data?.log) console.info("音乐源更新提示", data.log);
          return Promise.resolve();
        }
        return Promise.reject(
          new Error(`不支持的音乐源事件：${String(eventName)}`),
        );
      },
      utils,
    };
    return lx;
  }

  function respond(requestId, status, url, message) {
    void invoke("source_runtime_response", {
      request: {
        requestId,
        status,
        url: status ? url : undefined,
        message: status ? undefined : message,
      },
    }).catch(() => {});
  }

  window.__strmusicDispatchRequest = (payload) => {
    const requestId = payload?.requestId;
    if (typeof requestId !== "string" || !requestId) return;
    const handler = eventHandlers.request;
    if (typeof handler !== "function") {
      respond(requestId, false, null, "音乐源未注册 request 事件");
      return;
    }
    Promise.resolve()
      .then(() =>
        handler({
          source: payload.source,
          action: payload.action,
          info: payload.info,
        }),
      )
      .then((url) => {
        if (
          typeof url !== "string" ||
          url.length > 2048 ||
          !/^https?:\/\//i.test(url)
        ) {
          throw new Error("音乐源没有返回有效的 HTTP(S) 播放地址");
        }
        respond(requestId, true, url, null);
      })
      .catch((error) => {
        respond(requestId, false, null, errorMessage(error));
      });
  };

  window.addEventListener("error", (event) => {
    if (event.isTrusted) {
      reportFailure(event.message.replace(/^Uncaught\s*Error:\s*/, ""));
    }
  });
  window.addEventListener("unhandledrejection", (event) => {
    if (event.isTrusted) reportFailure(event.reason);
  });

  async function boot() {
    const bootstrap = await invoke("source_runtime_bootstrap");
    window.lx = createLx(bootstrap.source);
    await invoke("source_runtime_start");
  }

  boot().catch(reportFailure);
})();
