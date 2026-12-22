(function () {
  "use strict";

  var NAME = "__nergalAgent";
  if (Object.prototype.hasOwnProperty.call(globalThis, NAME)) return;

  var NODE_LIMIT = 300;
  var NAME_LIMIT = 80;
  var TEXT_LIMIT = 6000;
  var VALUE_LIMIT = 200;
  var HREF_LIMIT = 1000;
  var VISIT_LIMIT = 30000;
  var FIND_TEXT_LIMIT = 500000;
  var PAGE_STEP = 0.8;

  var SKIP = {
    script: 1, style: 1, noscript: 1, template: 1, head: 1, iframe: 1, frame: 1, object: 1, embed: 1,
  };
  var KNOWN_ROLES = {
    button: 1, link: 1, textbox: 1, searchbox: 1, checkbox: 1, radio: 1, combobox: 1, listbox: 1,
    option: 1, menuitem: 1, menuitemcheckbox: 1, menuitemradio: 1, tab: 1, switch: 1, slider: 1,
    spinbutton: 1, treeitem: 1,
  };
  var TEXT_INPUTS = {
    "": 1, text: 1, search: 1, email: 1, url: 1, tel: 1, password: 1, number: 1, date: 1,
    "datetime-local": 1, month: 1, time: 1, week: 1,
  };
  var WHOLE_VALUE_INPUTS = { number: 1, date: 1, "datetime-local": 1, month: 1, time: 1, week: 1 };
  var BUTTON_INPUTS = { button: 1, submit: 1, reset: 1, image: 1 };
  var LABELABLE = { input: 1, select: 1, textarea: 1, button: 1, meter: 1, output: 1, progress: 1 };
  var NAMED_KEYS = {
    Enter: 1, Tab: 1, Escape: 1, Backspace: 1, Delete: 1, Space: 1, ArrowUp: 1, ArrowDown: 1,
    ArrowLeft: 1, ArrowRight: 1, Home: 1, End: 1, PageUp: 1, PageDown: 1,
  };
  var FOCUSABLE =
    "a[href],button,input:not([type=hidden]),select,textarea,summary,[tabindex],[contenteditable]:not([contenteditable=false])";

  var inputValueSet = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
  var textareaValueSet = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set;

  var counter = 0;
  var refOfElement = new WeakMap();
  var elementOfRef = new Map();
  var cutSeen = false;

  function Fail(reason, message) {
    this.reason = reason;
    this.message = message;
  }

  function fail(reason, message) {
    return new Fail(reason, message);
  }

  function safe(value) {
    var text = String(value);
    if (typeof text.toWellFormed === "function") return text.toWellFormed();
    return text
      .replace(/[\ud800-\udbff](?![\udc00-\udfff])/g, "\ufffd")
      .replace(/(^|[^\ud800-\udbff])[\udc00-\udfff]/g, "$1\ufffd");
  }

  function squash(value) {
    if (value === null || value === undefined) return "";
    return safe(value).replace(/\s+/g, " ").trim();
  }

  function cut(text, max) {
    if (text.length <= max) return text;
    var points = Array.from(text);
    if (points.length <= max) return text;
    cutSeen = true;
    return points.slice(0, max).join("");
  }

  function weak(el) {
    if (typeof WeakRef === "function") return new WeakRef(el);
    return {
      deref: function () {
        return el;
      },
    };
  }

  function refFor(el) {
    var ref = refOfElement.get(el);
    if (!ref) {
      counter += 1;
      ref = "e" + counter;
      refOfElement.set(el, ref);
      elementOfRef.set(ref, weak(el));
    }
    return ref;
  }

  function resolve(ref) {
    if (typeof ref !== "string" || ref === "") throw fail("invalid_args", "ref must be a non-empty string");
    var held = elementOfRef.get(ref);
    var el = held && held.deref();
    if (!el || !el.isConnected) throw fail("stale_ref", "ref " + safe(ref) + " is not in the page any more");
    return el;
  }

  function styleOf(el) {
    try {
      return getComputedStyle(el);
    } catch (_) {
      return null;
    }
  }

  function hasBox(el) {
    var rects = el.getClientRects();
    for (var i = 0; i < rects.length; i += 1) {
      if (rects[i].width > 0 || rects[i].height > 0) return true;
    }
    return false;
  }

  function isVisible(el) {
    var style = styleOf(el);
    if (style && (style.display === "none" || style.visibility === "hidden" || style.visibility === "collapse")) {
      return false;
    }
    return hasBox(el);
  }

  function isDisabled(el) {
    if (el.disabled === true) return true;
    if (el.getAttribute("aria-disabled") === "true") return true;
    try {
      return el.matches(":disabled");
    } catch (_) {
      return false;
    }
  }

  function inputType(el) {
    return squash(el.getAttribute("type")).toLowerCase();
  }

  function isEditableHost(el) {
    if (el.isContentEditable === true) return true;
    var attr = el.getAttribute("contenteditable");
    return attr !== null && attr !== "false";
  }

  function isTextField(el) {
    var tag = el.localName;
    if (tag === "textarea") return true;
    return tag === "input" && TEXT_INPUTS[inputType(el)] === 1;
  }

  function roleOf(el) {
    var explicit = squash(el.getAttribute("role")).split(" ")[0];
    if (explicit && KNOWN_ROLES[explicit] === 1) return explicit;
    switch (el.localName) {
      case "a":
        return el.hasAttribute("href") ? "link" : null;
      case "button":
      case "summary":
        return "button";
      case "select":
        return el.multiple || Number(el.getAttribute("size")) > 1 ? "listbox" : "combobox";
      case "textarea":
        return "textbox";
      case "input": {
        var type = inputType(el);
        if (type === "hidden") return null;
        if (type === "checkbox" || type === "radio") return type;
        if (type === "number") return "spinbutton";
        if (type === "range") return "slider";
        if (type === "search") return "searchbox";
        if (BUTTON_INPUTS[type] === 1 || type === "file" || type === "color") return "button";
        return "textbox";
      }
      default:
        if (isEditableHost(el)) return "textbox";
        // The attribute, not the IDL property: links and images are draggable by default.
        if (el.getAttribute("draggable") === "true") return el.localName === "li" ? "listitem" : "generic";
        return null;
    }
  }

  function textWithoutControls(root) {
    var copy = root.cloneNode(true);
    var controls = copy.querySelectorAll("input,select,textarea,button");
    for (var i = 0; i < controls.length; i += 1) controls[i].remove();
    return squash(copy.textContent);
  }

  function labelledBy(el) {
    var ids = el.getAttribute("aria-labelledby");
    if (!ids) return "";
    var root = el.getRootNode ? el.getRootNode() : document;
    var parts = [];
    ids.split(/\s+/).forEach(function (id) {
      if (!id) return;
      var target = root && root.getElementById ? root.getElementById(id) : null;
      if (!target) target = document.getElementById(id);
      if (target) parts.push(squash(target.textContent));
    });
    return parts.join(" ").trim();
  }

  function labelText(el) {
    if (LABELABLE[el.localName] !== 1) return "";
    var parts = [];
    var id = el.getAttribute("id");
    if (id) {
      var root = el.getRootNode ? el.getRootNode() : document;
      var labels = root.querySelectorAll ? root.querySelectorAll("label") : [];
      for (var i = 0; i < labels.length; i += 1) {
        if (labels[i].getAttribute("for") === id) parts.push(textWithoutControls(labels[i]));
      }
    }
    var wrapper = el.closest("label");
    if (wrapper) parts.push(textWithoutControls(wrapper));
    return parts.join(" ").trim();
  }

  function contentName(el) {
    var text = squash(el.textContent);
    if (text) return text;
    var image = el.querySelector("img[alt]");
    return image ? squash(image.getAttribute("alt")) : "";
  }

  function nameOf(el) {
    var name = labelledBy(el);
    if (name) return name;
    name = squash(el.getAttribute("aria-label"));
    if (name) return name;
    name = labelText(el);
    if (name) return name;
    name = squash(el.getAttribute("placeholder"));
    if (name) return name;
    var tag = el.localName;
    if (tag === "input") {
      var type = inputType(el);
      if (BUTTON_INPUTS[type] === 1) {
        name = squash(el.getAttribute("value")) || squash(el.getAttribute("alt"));
        if (name) return name;
      }
      return squash(el.getAttribute("title"));
    }
    if (tag === "select" || tag === "textarea") return squash(el.getAttribute("title"));
    return contentName(el) || squash(el.getAttribute("title"));
  }

  function valueOf(el) {
    var tag = el.localName;
    if (tag === "select") {
      var picked = [];
      for (var i = 0; i < el.options.length; i += 1) {
        if (el.options[i].selected) picked.push(squash(el.options[i].label || el.options[i].textContent));
      }
      return picked.join(", ");
    }
    if (tag === "textarea") return squash(el.value);
    if (tag === "input") {
      var type = inputType(el);
      if (type === "password" || type === "file" || type === "checkbox" || type === "radio") return null;
      if (BUTTON_INPUTS[type] === 1) return null;
      return squash(el.value);
    }
    if (isEditableHost(el)) return squash(el.textContent);
    return null;
  }

  function describe(el) {
    var role = roleOf(el);
    var node = { ref: refFor(el), role: role || "generic", name: cut(nameOf(el), NAME_LIMIT) };
    var value = valueOf(el);
    if (value !== null && value !== "") node.value = cut(value, VALUE_LIMIT);
    if (el.localName === "a" && el.hasAttribute("href")) {
      node.href = cut(safe(el.getAttribute("href")), HREF_LIMIT);
    }
    if (el.localName === "input") {
      node.input_type = inputType(el) || "text";
      if (node.input_type === "checkbox" || node.input_type === "radio") node.checked = el.checked === true;
    } else if (el.getAttribute("aria-checked") !== null) {
      node.checked = el.getAttribute("aria-checked") === "true";
    }
    if (isDisabled(el)) node.disabled = true;
    return node;
  }

  function scan(wantText, textLimit) {
    var found = [];
    var tokens = [];
    var length = 0;
    var visited = 0;
    var truncated = false;
    var stop = false;

    function pushText(raw) {
      var text = safe(raw).replace(/\s+/g, " ");
      if (!text || length > textLimit) return;
      tokens.push(text);
      length += text.length;
    }

    function visit(el) {
      if (stop) return;
      if (visited >= VISIT_LIMIT) {
        truncated = true;
        stop = true;
        return;
      }
      visited += 1;
      var tag = el.localName;
      if (SKIP[tag] === 1) return;
      var style = styleOf(el);
      if (style && style.display === "none") return;
      var shown = !style || (style.visibility !== "hidden" && style.visibility !== "collapse");
      var block = !!style && !!style.display && style.display.indexOf("inline") !== 0 && style.display !== "contents";
      if (block) tokens.push("\n");
      if (shown && roleOf(el) && hasBox(el)) {
        if (found.length >= NODE_LIMIT) {
          truncated = true;
          if (!wantText) stop = true;
        } else {
          found.push(el);
        }
      }
      if (tag !== "select" && tag !== "textarea") {
        for (var child = el.firstChild; child && !stop; child = child.nextSibling) {
          if (child.nodeType === 1) visit(child);
          else if (child.nodeType === 3 && shown && wantText) pushText(child.nodeValue);
        }
        var shadow = el.shadowRoot;
        if (shadow) {
          for (var inner = shadow.firstChild; inner && !stop; inner = inner.nextSibling) {
            if (inner.nodeType === 1) visit(inner);
            else if (inner.nodeType === 3 && wantText) pushText(inner.nodeValue);
          }
        }
      }
      if (block) tokens.push("\n");
    }

    var root = document.body || document.documentElement;
    if (root) visit(root);

    var text = tokens
      .join("")
      .split("\n")
      .map(function (line) {
        return line.replace(/[ \t]+/g, " ").trim();
      })
      .filter(function (line) {
        return line !== "";
      })
      .join("\n");
    return { elements: found, text: text, truncated: truncated };
  }

  function scrollInto(el) {
    if (typeof el.scrollIntoView !== "function") return;
    try {
      el.scrollIntoView({ block: "center", inline: "nearest", behavior: "instant" });
    } catch (_) {
      el.scrollIntoView();
    }
  }

  function requireActionable(el, ref) {
    if (isDisabled(el)) throw fail("not_actionable", ref + " is disabled");
    if (!hasBox(el)) throw fail("not_actionable", ref + " is not visible");
  }

  function focusElement(el) {
    var target = el.matches(FOCUSABLE) ? el : el.closest(FOCUSABLE);
    if (target && typeof target.focus === "function") {
      try {
        target.focus({ preventScroll: true });
      } catch (_) {
        target.focus();
      }
    }
  }

  function mouseInit(el, button, buttons, detail) {
    var box = el.getBoundingClientRect();
    return {
      bubbles: true,
      cancelable: true,
      composed: true,
      view: globalThis,
      clientX: box.left + box.width / 2,
      clientY: box.top + box.height / 2,
      button: button,
      buttons: buttons,
      detail: detail,
    };
  }

  function fireMouse(el, type, init, bubbles) {
    var event = new MouseEvent(type, Object.assign({}, init, bubbles === false ? { bubbles: false } : {}));
    return el.dispatchEvent(event);
  }

  function firePointer(el, type, init, bubbles) {
    var options = Object.assign({}, init, { pointerId: 1, pointerType: "mouse", isPrimary: true });
    if (bubbles === false) options.bubbles = false;
    var Pointer = typeof PointerEvent === "function" ? PointerEvent : MouseEvent;
    return el.dispatchEvent(new Pointer(type, options));
  }

  function pressAt(el, button, detail) {
    var bit = button === 0 ? 1 : button === 1 ? 4 : 2;
    var down = mouseInit(el, button, bit, detail);
    firePointer(el, "pointerdown", down);
    if (fireMouse(el, "mousedown", down)) focusElement(el);
    var up = mouseInit(el, button, 0, detail);
    firePointer(el, "pointerup", up);
    fireMouse(el, "mouseup", up);
  }

  function click(ref, opts) {
    var options = opts || {};
    var el = resolve(ref);
    requireActionable(el, ref);
    scrollInto(el);
    var which = options.button || "left";
    if (which === "right") {
      pressAt(el, 2, 1);
      fireMouse(el, "contextmenu", mouseInit(el, 2, 0, 1));
    } else if (which === "middle") {
      pressAt(el, 1, 1);
      fireMouse(el, "auxclick", mouseInit(el, 1, 0, 1));
    } else if (which === "left") {
      pressAt(el, 0, 1);
      el.click();
      if (options.double === true) {
        pressAt(el, 0, 2);
        el.click();
        fireMouse(el, "dblclick", mouseInit(el, 0, 0, 2));
      }
    } else {
      throw fail("invalid_args", "button must be left, right or middle");
    }
    return {};
  }

  function hover(ref) {
    var el = resolve(ref);
    requireActionable(el, ref);
    scrollInto(el);
    var init = mouseInit(el, 0, 0, 0);
    firePointer(el, "pointerover", init);
    firePointer(el, "pointerenter", init, false);
    fireMouse(el, "mouseover", init);
    fireMouse(el, "mouseenter", init, false);
    firePointer(el, "pointermove", init);
    fireMouse(el, "mousemove", init);
    return {};
  }

  function nativeSet(el, value) {
    (el.localName === "textarea" ? textareaValueSet : inputValueSet).call(el, value);
  }

  function inputEvent(type, init) {
    var options = Object.assign({ bubbles: true, composed: true }, init);
    return typeof InputEvent === "function" ? new InputEvent(type, options) : new Event(type, options);
  }

  function selectionOf(el) {
    var value = el.value;
    var start = null;
    var end = null;
    try {
      start = el.selectionStart;
      end = el.selectionEnd;
    } catch (_) {
      start = null;
    }
    if (start === null || start === undefined) return { start: value.length, end: value.length };
    return { start: start, end: end };
  }

  function setCaret(el, at) {
    try {
      el.setSelectionRange(at, at);
    } catch (_) {
      return;
    }
  }

  function replaceRange(el, start, end, text) {
    var value = el.value;
    nativeSet(el, value.slice(0, start) + text + value.slice(end));
    setCaret(el, start + text.length);
  }

  function insertIntoField(el, text) {
    var before = inputEvent("beforeinput", { cancelable: true, data: text, inputType: "insertText" });
    if (!el.dispatchEvent(before)) return false;
    var range = selectionOf(el);
    replaceRange(el, range.start, range.end, text);
    el.dispatchEvent(inputEvent("input", { data: text, inputType: "insertText" }));
    return true;
  }

  function deleteFromField(el, forward) {
    var range = selectionOf(el);
    var start = range.start;
    var end = range.end;
    if (start === end) {
      if (forward) end = Math.min(el.value.length, end + 1);
      else start = Math.max(0, start - 1);
    }
    if (start === end) return;
    var type = forward ? "deleteContentForward" : "deleteContentBackward";
    var before = inputEvent("beforeinput", { cancelable: true, inputType: type });
    if (!el.dispatchEvent(before)) return;
    replaceRange(el, start, end, "");
    el.dispatchEvent(inputEvent("input", { inputType: type }));
  }

  function selectContents(el) {
    var selection = getSelection();
    var range = document.createRange();
    range.selectNodeContents(el);
    selection.removeAllRanges();
    selection.addRange(range);
    return selection;
  }

  function insertIntoEditable(el, text) {
    if (!document.execCommand("insertText", false, text)) {
      throw fail("not_actionable", "the element does not take typed text");
    }
  }

  function keyEvent(el, type, spec, key) {
    var event = new KeyboardEvent(type, {
      key: key,
      code: codeOf(key),
      ctrlKey: spec.ctrl,
      altKey: spec.alt,
      shiftKey: spec.shift,
      metaKey: spec.meta,
      bubbles: true,
      cancelable: true,
      composed: true,
      view: globalThis,
    });
    return el.dispatchEvent(event);
  }

  function codeOf(key) {
    if (/^[a-zA-Z]$/.test(key)) return "Key" + key.toUpperCase();
    if (/^[0-9]$/.test(key)) return "Digit" + key;
    if (key === " ") return "Space";
    return key.length > 1 ? key : "";
  }

  var NO_MODS = { ctrl: false, alt: false, shift: false, meta: false };

  function requireTextTarget(el, ref) {
    if (isEditableHost(el) && !isTextField(el)) return;
    if (!isTextField(el)) throw fail("not_actionable", ref + " is not a text field");
    if (isDisabled(el) || el.readOnly) throw fail("not_actionable", ref + " is not editable");
  }

  function submitFormOf(el, required) {
    var form = el.form || el.closest("form");
    if (!form) {
      if (required === false) return;
      throw fail("not_actionable", "the element is not inside a form");
    }
    if (typeof form.requestSubmit === "function") form.requestSubmit();
    else form.submit();
  }

  function writesWholeValue(el) {
    return el.localName === "input" && WHOLE_VALUE_INPUTS[inputType(el)] === 1;
  }

  function typeWholeValue(el, text, append) {
    var accepted = [];
    Array.from(text).forEach(function (ch) {
      var key = ch === "\n" ? "Enter" : ch;
      var down = keyEvent(el, "keydown", NO_MODS, key);
      if (down && keyEvent(el, "keypress", NO_MODS, key)) accepted.push(ch);
      keyEvent(el, "keyup", NO_MODS, key);
    });
    var next = (append ? el.value : "") + accepted.join("");
    if (el.value === next) return;
    var before = inputEvent("beforeinput", { cancelable: true, data: next, inputType: "insertText" });
    if (!el.dispatchEvent(before)) return;
    nativeSet(el, next);
    if (next !== "" && el.value === "") throw fail("not_actionable", "the field refused the typed value");
    el.dispatchEvent(inputEvent("input", { data: next, inputType: "insertText" }));
  }

  function type(ref, text, opts) {
    var options = opts || {};
    if (typeof text !== "string") throw fail("invalid_args", "text must be a string");
    var el = resolve(ref);
    requireTextTarget(el, ref);
    scrollInto(el);
    focusElement(el);
    if (isTextField(el) && writesWholeValue(el)) {
      typeWholeValue(el, text, options.append === true);
    } else if (isTextField(el)) {
      if (options.append === true) {
        setCaret(el, el.value.length);
      } else if (el.value !== "") {
        el.select();
        replaceRange(el, 0, el.value.length, "");
        el.dispatchEvent(inputEvent("input", { inputType: "deleteContentBackward" }));
      }
      Array.from(text).forEach(function (ch) {
        var key = ch === "\n" ? "Enter" : ch;
        var down = keyEvent(el, "keydown", NO_MODS, key);
        if (down && keyEvent(el, "keypress", NO_MODS, key)) insertIntoField(el, ch);
        keyEvent(el, "keyup", NO_MODS, key);
      });
    } else {
      var selection = selectContents(el);
      if (options.append === true) selection.collapseToEnd();
      if (text === "") {
        if (options.append !== true) document.execCommand("delete");
      } else {
        insertIntoEditable(el, text);
      }
    }
    if (options.submit === true) submitFormOf(el);
    return {};
  }

  function optionMatches(option, wanted) {
    return option.value === wanted || squash(option.label || option.textContent) === squash(wanted);
  }

  function chooseOptions(el, ref, wanted) {
    var matched = [];
    wanted.forEach(function (item) {
      var hit = null;
      for (var i = 0; i < el.options.length; i += 1) {
        if (optionMatches(el.options[i], item)) {
          hit = el.options[i];
          break;
        }
      }
      if (!hit || hit.disabled) throw fail("not_actionable", ref + " has no selectable option " + safe(JSON.stringify(item)));
      matched.push(hit);
    });
    if (el.multiple) {
      for (var j = 0; j < el.options.length; j += 1) el.options[j].selected = matched.indexOf(el.options[j]) >= 0;
    } else {
      matched[0].selected = true;
    }
    el.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  }

  function select(ref, values) {
    var wanted = typeof values === "string" ? [values] : values;
    if (!Array.isArray(wanted) || wanted.length === 0 || !wanted.every(function (v) { return typeof v === "string"; })) {
      throw fail("invalid_args", "values must be a non-empty list of strings");
    }
    var el = resolve(ref);
    if (el.localName !== "select") throw fail("not_actionable", ref + " is not a select");
    requireActionable(el, ref);
    if (!el.multiple && wanted.length !== 1) throw fail("invalid_args", ref + " takes a single value");
    chooseOptions(el, ref, wanted);
    return {};
  }

  function fillOne(field) {
    var ref = field.ref;
    var value = field.value;
    var el = resolve(ref);
    var tag = el.localName;
    if (typeof value === "boolean") {
      var kind = tag === "input" ? inputType(el) : "";
      if (kind !== "checkbox" && kind !== "radio") throw fail("not_actionable", ref + " is not a checkbox or radio");
      requireActionable(el, ref);
      if (el.checked === value) return el;
      if (kind === "radio" && !value) throw fail("not_actionable", ref + " is a radio and cannot be unchecked");
      el.click();
      return el;
    }
    if (typeof value !== "string") throw fail("invalid_args", "value of " + safe(ref) + " must be a string or a boolean");
    if (tag === "select") {
      requireActionable(el, ref);
      chooseOptions(el, ref, [value]);
      return el;
    }
    requireTextTarget(el, ref);
    scrollInto(el);
    if (isTextField(el)) {
      nativeSet(el, value);
      el.dispatchEvent(inputEvent("input", { data: value, inputType: "insertReplacementText" }));
    } else {
      focusElement(el);
      selectContents(el);
      if (value === "") document.execCommand("delete");
      else insertIntoEditable(el, value);
    }
    el.dispatchEvent(new Event("change", { bubbles: true }));
    return el;
  }

  function fill(fields, submit) {
    if (!Array.isArray(fields) || fields.length === 0) throw fail("invalid_args", "fields must be a non-empty list");
    fields.forEach(function (field) {
      if (!field || typeof field.ref !== "string") throw fail("invalid_args", "every field needs a ref");
    });
    var last = null;
    fields.forEach(function (field) {
      last = fillOne(field);
    });
    if (submit === true && last) submitFormOf(last);
    return {};
  }

  function parseKey(spec) {
    var invalid = function (why) {
      return fail("invalid_args", why);
    };
    if (typeof spec !== "string" || spec === "") throw invalid("key must be a non-empty string");
    var mods;
    var key;
    if (spec.slice(-1) === "+") {
      var rest = spec.slice(0, -1);
      if (rest === "") {
        mods = "";
      } else if (rest.slice(-1) === "+") {
        mods = rest.slice(0, -1);
      } else {
        throw invalid("unknown key `" + safe(spec) + "`");
      }
      key = "+";
    } else {
      var cutAt = spec.lastIndexOf("+");
      mods = cutAt < 0 ? "" : spec.slice(0, cutAt);
      key = cutAt < 0 ? spec : spec.slice(cutAt + 1);
    }
    var single = Array.from(key).length === 1 && !/[\u0000-\u001f\u007f-\u009f]/.test(key);
    var fn = /^F(\d+)$/.exec(key);
    var functionKey = fn !== null && Number(fn[1]) >= 1 && Number(fn[1]) <= 12 && fn[1].length <= 2;
    if (!single && NAMED_KEYS[key] !== 1 && !functionKey) throw invalid("unknown key `" + safe(key) + "`");
    var parsed = { key: key, ctrl: false, alt: false, shift: false, meta: false };
    if (mods !== "") {
      mods.split("+").forEach(function (mod) {
        if (mod === "Control") parsed.ctrl = true;
        else if (mod === "Alt") parsed.alt = true;
        else if (mod === "Shift") parsed.shift = true;
        else if (mod === "Meta") parsed.meta = true;
        else throw invalid("unknown modifier `" + safe(mod) + "`");
      });
    }
    return parsed;
  }

  function eventKey(spec) {
    if (spec.key === "Space") return " ";
    if (/^[a-zA-Z]$/.test(spec.key) && (spec.ctrl || spec.alt || spec.meta)) {
      return spec.shift ? spec.key.toUpperCase() : spec.key.toLowerCase();
    }
    return spec.key;
  }

  function tabFrom(current, backwards) {
    var all = Array.prototype.slice.call(document.querySelectorAll(FOCUSABLE)).filter(function (el) {
      var index = el.getAttribute("tabindex");
      return !isDisabled(el) && !(index !== null && Number(index) < 0) && hasBox(el);
    });
    if (all.length === 0) return;
    var at = all.indexOf(current);
    var next = backwards ? (at <= 0 ? all.length - 1 : at - 1) : at < 0 || at === all.length - 1 ? 0 : at + 1;
    all[next].focus();
  }

  function activates(el) {
    var tag = el.localName;
    if (tag === "button" || tag === "summary" || tag === "a") return true;
    if (tag !== "input") return false;
    var kind = inputType(el);
    return BUTTON_INPUTS[kind] === 1 || kind === "checkbox" || kind === "radio";
  }

  function applyDefault(el, spec, key) {
    var field = isTextField(el);
    var editable = field || isEditableHost(el);
    if (spec.ctrl || spec.meta) {
      if (key.toLowerCase() === "a") {
        if (field) el.select();
        else if (isEditableHost(el)) selectContents(el);
        else selectContents(document.body || document.documentElement);
      }
      return;
    }
    if (spec.alt) return;
    var name = spec.key;
    if (name === "Tab") {
      tabFrom(el, spec.shift);
    } else if (name === "Enter") {
      if (el.localName === "textarea") insertIntoField(el, "\n");
      else if (field) submitFormOf(el, false);
      else if (isEditableHost(el)) document.execCommand("insertParagraph");
      else if (activates(el) && el.localName !== "input") el.click();
      else if (activates(el) && BUTTON_INPUTS[inputType(el)] === 1) el.click();
    } else if (name === "Space") {
      if (activates(el)) el.click();
      else if (field) insertIntoField(el, " ");
      else if (isEditableHost(el)) insertIntoEditable(el, " ");
    } else if (name === "Backspace" || name === "Delete") {
      if (field) deleteFromField(el, name === "Delete");
      else if (isEditableHost(el)) document.execCommand(name === "Delete" ? "forwardDelete" : "delete");
    } else if ((name === "ArrowUp" || name === "ArrowDown") && el.localName === "select") {
      var at = el.selectedIndex + (name === "ArrowDown" ? 1 : -1);
      if (at >= 0 && at < el.options.length) {
        el.selectedIndex = at;
        el.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
        el.dispatchEvent(new Event("change", { bubbles: true }));
      }
    } else if (Array.from(name).length === 1 && editable) {
      if (field) insertIntoField(el, key);
      else insertIntoEditable(el, key);
    }
  }

  function press(keySpec, ref) {
    var spec = parseKey(keySpec);
    var el;
    if (ref !== null && ref !== undefined) {
      el = resolve(ref);
      focusElement(el);
    } else {
      el = document.activeElement || document.body;
    }
    if (!el) throw fail("not_actionable", "there is no element to press the key on");
    var key = eventKey(spec);
    var printable = Array.from(key).length === 1 && !spec.ctrl && !spec.alt && !spec.meta;
    var proceed = keyEvent(el, "keydown", spec, key);
    if (proceed && (printable || spec.key === "Enter") && !spec.ctrl && !spec.alt && !spec.meta) {
      proceed = keyEvent(el, "keypress", spec, key);
    }
    if (proceed) applyDefault(el, spec, key);
    keyEvent(el, "keyup", spec, key);
    return {};
  }

  function scrollerOf(el) {
    return el === document.body || el === document.documentElement ? null : el;
  }

  function scroll(ref, direction) {
    var el = ref === null || ref === undefined ? null : resolve(ref);
    var box = el ? scrollerOf(el) : null;
    if (el && (direction === null || direction === undefined)) {
      scrollInto(el);
      return {};
    }
    if (!el && (direction === null || direction === undefined)) throw fail("invalid_args", "scroll needs a ref or a direction");
    if (["up", "down", "left", "right", "top", "bottom"].indexOf(direction) < 0) {
      throw fail("invalid_args", "direction must be up, down, left, right, top or bottom");
    }
    var view = box ? { w: box.clientWidth, h: box.clientHeight } : { w: innerWidth, h: innerHeight };
    var root = document.scrollingElement || document.documentElement;
    var maxTop = box ? box.scrollHeight - box.clientHeight : root.scrollHeight - view.h;
    var maxLeft = box ? box.scrollWidth - box.clientWidth : root.scrollWidth - view.w;
    if (box && maxTop <= 0 && maxLeft <= 0) throw fail("not_actionable", ref + " does not scroll");
    var top = box ? box.scrollTop : scrollY;
    var left = box ? box.scrollLeft : scrollX;
    if (direction === "top") top = 0;
    else if (direction === "bottom") top = Math.max(0, maxTop);
    else if (direction === "down") top += Math.max(1, view.h * PAGE_STEP);
    else if (direction === "up") top -= Math.max(1, view.h * PAGE_STEP);
    else if (direction === "right") left += Math.max(1, view.w * PAGE_STEP);
    else left -= Math.max(1, view.w * PAGE_STEP);
    top = Math.max(0, Math.min(top, Math.max(0, maxTop)));
    left = Math.max(0, Math.min(left, Math.max(0, maxLeft)));
    var target = { top: top, left: left, behavior: "instant" };
    if (box) box.scrollTo(target);
    else scrollTo(target);
    return { scrollX: box ? box.scrollLeft : scrollX, scrollY: box ? box.scrollTop : scrollY };
  }

  function drag(fromRef, toRef) {
    var from = resolve(fromRef);
    var to = resolve(toRef);
    requireActionable(from, fromRef);
    requireActionable(to, toRef);
    scrollInto(from);
    var transfer = typeof DataTransfer === "function" ? new DataTransfer() : null;
    var fired = [];
    var dragEvent = function (el, kind) {
      var init = Object.assign(mouseInit(el, 0, 1, 0), { dataTransfer: transfer });
      var event;
      try {
        event = new DragEvent(kind, init);
      } catch (_) {
        event = new MouseEvent(kind, init);
      }
      el.dispatchEvent(event);
      fired.push(kind);
    };
    var down = mouseInit(from, 0, 1, 1);
    firePointer(from, "pointerdown", down);
    fireMouse(from, "mousedown", down);
    dragEvent(from, "dragstart");
    [from, to, to].forEach(function (stop) {
      var move = mouseInit(stop, 0, 1, 0);
      firePointer(stop, "pointermove", move);
      fireMouse(stop, "mousemove", move);
    });
    dragEvent(from, "drag");
    dragEvent(to, "dragenter");
    dragEvent(to, "dragover");
    dragEvent(to, "drop");
    dragEvent(from, "dragend");
    var up = mouseInit(to, 0, 0, 1);
    firePointer(to, "pointerup", up);
    fireMouse(to, "mouseup", up);
    return { fired: fired };
  }

  function normalized(text) {
    return squash(text);
  }

  function find(query) {
    var q = query || {};
    var met = true;
    if (typeof q.text === "string" || typeof q.text_gone === "string") {
      var page = scan(true, FIND_TEXT_LIMIT).text.replace(/\n/g, " ");
      if (typeof q.text === "string") met = met && page.indexOf(normalized(q.text)) >= 0;
      if (typeof q.text_gone === "string") met = met && page.indexOf(normalized(q.text_gone)) < 0;
    }
    if (met && typeof q.selector === "string") {
      var matches;
      try {
        matches = document.querySelectorAll(q.selector);
      } catch (_) {
        throw fail("invalid_args", "selector is not valid CSS");
      }
      var any = false;
      for (var i = 0; i < matches.length && !any; i += 1) any = isVisible(matches[i]);
      met = any;
    }
    return { met: met };
  }

  function snapshot(opts) {
    var options = opts || {};
    cutSeen = false;
    var wantText = options.text !== false;
    var result = scan(wantText, TEXT_LIMIT);
    var out = { nodes: result.elements.map(describe) };
    if (wantText) out.text = cut(result.text, TEXT_LIMIT);
    out.truncated = result.truncated || cutSeen;
    return out;
  }

  function info(ref) {
    var el = resolve(ref);
    cutSeen = false;
    var node = describe(el);
    node.tag = el.localName;
    node.visible = isVisible(el);
    node.text = cut(squash(el.textContent), VALUE_LIMIT);
    return node;
  }

  function rect(ref) {
    var root = document.documentElement;
    var box;
    if (ref === null || ref === undefined) {
      box = { left: 0, top: 0, width: innerWidth, height: innerHeight };
    } else {
      var el = resolve(ref);
      scrollInto(el);
      box = el.getBoundingClientRect();
    }
    return {
      x: box.left,
      y: box.top,
      width: box.width,
      height: box.height,
      devicePixelRatio: devicePixelRatio,
      scrollHeight: Math.max(root ? root.scrollHeight : 0, document.body ? document.body.scrollHeight : 0),
      scrollWidth: Math.max(root ? root.scrollWidth : 0, document.body ? document.body.scrollWidth : 0),
    };
  }

  function attachFiles(ref, files) {
    if (!Array.isArray(files) || files.length === 0) throw fail("invalid_args", "files must be a non-empty list");
    var el = resolve(ref);
    if (el.localName !== "input" || inputType(el) !== "file") throw fail("no_file_chooser", ref + " is not a file input");
    if (isDisabled(el)) throw fail("not_actionable", ref + " is disabled");
    if (typeof DataTransfer !== "function") throw fail("no_file_chooser", "the page cannot build a file list");
    var transfer = new DataTransfer();
    var names = [];
    files.forEach(function (file) {
      var binary = atob(file.b64);
      var bytes = new Uint8Array(binary.length);
      for (var i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
      transfer.items.add(new File([bytes], file.name, { type: file.mime || "" }));
      names.push(safe(file.name));
    });
    el.files = transfer.files;
    el.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
    return { attached: el.files ? el.files.length : 0, names: names };
  }

  function url() {
    return { url: safe(location.href), title: squash(document.title) };
  }

  function entry(work) {
    return function () {
      try {
        var out = work.apply(null, arguments);
        return JSON.stringify(Object.assign({ ok: true }, out));
      } catch (error) {
        if (error instanceof Fail) {
          return JSON.stringify({ ok: false, error: error.reason, message: error.message });
        }
        var message = error && error.message ? error.message : String(error);
        return JSON.stringify({ ok: false, error: "script_error", message: cut(safe(message), 300) });
      }
    };
  }

  var api = {
    snapshot: entry(snapshot),
    info: entry(info),
    rect: entry(rect),
    click: entry(click),
    hover: entry(hover),
    type: entry(type),
    fill: entry(fill),
    select: entry(select),
    press: entry(press),
    scroll: entry(scroll),
    drag: entry(drag),
    find: entry(find),
    attachFiles: entry(attachFiles),
    url: entry(url),
  };

  Object.defineProperty(globalThis, NAME, {
    value: Object.freeze(api),
    writable: false,
    configurable: false,
    enumerable: false,
  });
})();
