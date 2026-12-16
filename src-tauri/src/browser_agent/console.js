(function () {
  "use strict";

  var NAME = "__NERGAL_CONSOLE_NAME__";
  if (Object.prototype.hasOwnProperty.call(window, NAME)) return;

  var RING = 200;
  var TEXT = 500;
  var RESULT_LIMIT = 64 * 1024;
  var CONSOLE_LIMIT = 1024 * 1024;
  var ERROR_LIMIT = 4096;
  var ERROR_PREFIX = "script error: ";
  var ERROR_FALLBACK = "the script threw an error";
  var TRUNCATED = '{"ok":true,"entries":[],"next":0,"truncated":true}';
  var KEPT = 8;
  var LEVELS = ["log", "info", "warn", "error", "debug"];

  var uncurry = Function.prototype.bind.bind(Function.prototype.call);
  var push = uncurry(Array.prototype.push);
  var shift = uncurry(Array.prototype.shift);
  var join = uncurry(Array.prototype.join);
  var apply = uncurry(Function.prototype.apply);
  var stringify = JSON.stringify;
  var slice = uncurry(String.prototype.slice);
  var failure = Error;
  var toText = String;
  var freeze = Object.freeze;
  var define = Object.defineProperty;
  var floor = Math.floor;
  var random = Math.random;
  var now = Date.now;
  var isArray = Array.isArray;
  var fromChars = Array.from;
  var addListener = uncurry(EventTarget.prototype.addEventListener);

  var documentToken = (function () {
    var token = "";
    for (var i = 0; i < 4; i += 1) token += toText(floor(random() * 65536) + 65536).slice(1);
    return token + toText(now() % 100000);
  })();

  var ring = [];
  var kept = [];
  var nextId = 1;

  function wellFormed(text) {
    if (typeof text.toWellFormed === "function") return text.toWellFormed();
    return text
      .replace(/[\ud800-\udbff](?![\udc00-\udfff])/g, "\ufffd")
      .replace(/(^|[^\ud800-\udbff])[\udc00-\udfff]/g, "$1\ufffd");
  }

  function clip(text) {
    var points = text.length > TEXT ? fromChars(text) : null;
    return wellFormed(points && points.length > TEXT ? join(points.slice(0, TEXT), "") : text);
  }

  function show(value) {
    try {
      if (typeof value === "string") return value;
      if (value instanceof Error) return value.stack ? toText(value.stack) : toText(value);
      if (typeof value === "object" && value !== null) {
        var json = stringify(value);
        return json === undefined ? toText(value) : json;
      }
      return toText(value);
    } catch (_) {
      return "[unprintable]";
    }
  }

  function record(level, parts) {
    var texts = [];
    for (var i = 0; i < parts.length; i += 1) push(texts, show(parts[i]));
    push(ring, { id: nextId, level: level, text: clip(join(texts, " ")) });
    nextId += 1;
    if (ring.length > RING) shift(ring);
  }

  var pageConsole = window.console;
  LEVELS.forEach(function (level) {
    var original = pageConsole[level];
    if (typeof original !== "function") return;
    pageConsole[level] = function () {
      try {
        record(level, arguments);
      } catch (_) {
        void 0;
      }
      return apply(original, this, arguments);
    };
  });

  addListener(window, "error", function (event) {
    try {
      var text = event.message ? toText(event.message) : show(event.error);
      if (event.filename) text += " (" + toText(event.filename) + ":" + toText(event.lineno) + ")";
      record("error", [text]);
    } catch (_) {
      void 0;
    }
  });

  addListener(window, "unhandledrejection", function (event) {
    try {
      record("error", ["Unhandled rejection: " + show(event.reason)]);
    } catch (_) {
      void 0;
    }
  });

  function read(after, level, limit) {
    var start = typeof after === "number" && after > 0 ? after : 0;
    var cap = typeof limit === "number" && limit >= 1 ? (limit > RING ? RING : floor(limit)) : 50;
    var wanted = typeof level === "string" ? level : null;
    var entries = [];
    var next = start;
    for (var i = 0; i < ring.length && entries.length < cap; i += 1) {
      var item = ring[i];
      if (item.id <= start) continue;
      next = item.id;
      if (wanted === null || item.level === wanted) push(entries, { id: item.id, level: item.level, text: item.text });
    }
    return stringify({ ok: true, document: documentToken, entries: entries, next: next });
  }

  function bound(text) {
    if (typeof text !== "string" || text.length > CONSOLE_LIMIT) {
      return TRUNCATED;
    }
    return text;
  }

  function readCapped(after, level, limit) {
    return bound(read(after, level, limit));
  }

  function scriptError(error) {
    var text = ERROR_FALLBACK;
    try {
      var message = typeof error === "string" ? error : error.message;
      if (typeof message === "string") text = message;
    } catch (_) {
      void 0;
    }
    return slice(ERROR_PREFIX + slice(text, 0, ERROR_LIMIT), 0, ERROR_LIMIT);
  }

  function capture(value) {
    var text;
    try {
      text = stringify(value);
    } catch (_) {
      throw new failure("the returned value cannot be serialized to JSON");
    }
    if (typeof text !== "string") return undefined;
    return slice(text, 0, RESULT_LIMIT + 1);
  }

  function put(id, tag, text) {
    push(kept, { id: id, tag: tag, text: text });
    if (kept.length > KEPT) shift(kept);
  }

  function keep(id, text) {
    if (typeof text === "string") put(id, "v", text);
    else put(id, "u", "");
  }

  function fail(id, error) {
    put(id, "e", scriptError(error));
  }

  function take(id) {
    for (var i = 0; i < kept.length; i += 1) {
      if (kept[i].id === id) {
        var item = kept[i];
        for (var j = i; j < kept.length - 1; j += 1) kept[j] = kept[j + 1];
        kept.length -= 1;
        return item.tag + item.text;
      }
    }
    return "x";
  }

  define(window, NAME, {
    value: freeze({
      read: read,
      readCapped: readCapped,
      bound: bound,
      capture: capture,
      scriptError: scriptError,
      keep: keep,
      fail: fail,
      take: take,
    }),
    writable: false,
    configurable: false,
    enumerable: false,
  });
})();
