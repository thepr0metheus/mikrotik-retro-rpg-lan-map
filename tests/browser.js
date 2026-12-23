'use strict';

/*
 * A page of the map with no browser: enough of the document for the page's own scripts to run in node.
 *
 * The page is opened the way a browser opens it — its html is read, every <script src> in it is run in its order, and what
 * the page asks the server for comes from the answers it is handed. So a script the html does not list, a name two scripts
 * share, an exception in the drawing are all seen here. What is not here is the look of things: nothing is laid out, and an
 * element's rectangle on the screen is empty.
 */

const fs = require('fs');
const path = require('path');
const vm = require('vm');

const WEB = path.join(__dirname, '..', 'web');
const VOID = new Set(['meta', 'link', 'input', 'br', 'hr', 'img']);
const kebab = (name) => name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);

/** A piece of text between the elements. */
class Words {
  constructor(text) {
    this.text = String(text);
    this.parentNode = null;
  }

  get textContent() {
    return this.text;
  }

  cloneNode() {
    return new Words(this.text);
  }

  remove() {
    Element.take(this);
  }
}

class Element {
  constructor(tag, document) {
    this.localName = tag;
    this.ownerDocument = document;
    this.parentNode = null;
    this.childNodes = [];
    this.attributes = new Map();
    this.listeners = new Map();
    this.style = { setProperty: (name, value) => { this.style[name] = value; } };
    this.hidden = false;
    //: What has been written and ticked by hand: until then a field shows what it came with.
    Object.assign(this, { written: null, ticked: null, selectionStart: null, selectionEnd: null });
    //: How far down it is scrolled, and how far its beginning is above the edge of the screen: see measured().
    Object.assign(this, { down: 0, above: 0 });
    const own = this;
    this.dataset = new Proxy({}, {
      get: (_, name) => own.getAttribute(`data-${kebab(name)}`) ?? undefined,
      set: (_, name, value) => { own.setAttribute(`data-${kebab(name)}`, value); return true; },
      deleteProperty: (_, name) => { own.attributes.delete(`data-${kebab(name)}`); return true; },
      has: (_, name) => own.attributes.has(`data-${kebab(name)}`),
    });
    this.classList = {
      list: () => (own.getAttribute('class') || '').split(/\s+/).filter(Boolean),
      write: (names) => own.setAttribute('class', [...new Set(names)].join(' ')),
      add: (...names) => own.classList.write([...own.classList.list(), ...names]),
      remove: (...names) => own.classList.write(own.classList.list().filter((name) => !names.includes(name))),
      contains: (name) => own.classList.list().includes(name),
      toggle: (name, on = !own.classList.contains(name)) => { own.classList[on ? 'add' : 'remove'](name); return on; },
    };
  }

  get tagName() { return this.localName.toUpperCase(); }

  get id() { return this.getAttribute('id') || ''; }

  set id(value) { this.setAttribute('id', value); }

  get className() { return this.getAttribute('class') || ''; }

  set className(value) { this.setAttribute('class', value); }

  // --- a field: what it came with stands in its attributes, what was done to it since does not ----
  get name() { return this.getAttribute('name') || ''; }

  set name(value) { this.setAttribute('name', value); }

  get defaultValue() { return this.getAttribute('value') || ''; }

  set defaultValue(value) { this.setAttribute('value', value); }

  get value() { return this.written ?? this.defaultValue; }

  set value(value) { this.written = String(value); }

  get defaultChecked() { return this.hasAttribute('checked'); }

  set defaultChecked(on) { if (on) this.setAttribute('checked', ''); else this.removeAttribute('checked'); }

  get checked() { return this.ticked ?? this.defaultChecked; }

  set checked(on) { this.ticked = Boolean(on); }

  setSelectionRange(start, end) { Object.assign(this, { selectionStart: start, selectionEnd: end }); }

  getAttribute(name) { return this.attributes.has(name) ? this.attributes.get(name) : null; }

  setAttribute(name, value) { this.attributes.set(name, String(value)); }

  removeAttribute(name) { this.attributes.delete(name); }

  hasAttribute(name) { return this.attributes.has(name); }

  // --- the tree ---------------------------------------------------------------------------------
  static take(node) {
    if (!node.parentNode) return;
    // The cursor does not stay in a field that has been taken off the page.
    const { ownerDocument: page } = node;
    if (page && page.activeElement && node.contains(page.activeElement)) page.activeElement = null;
    const row = node.parentNode.childNodes;
    row.splice(row.indexOf(node), 1);
    node.parentNode = null;
  }

  put(at, nodes) {
    const ready = nodes.map((node) => (node instanceof Element || node instanceof Words ? node : new Words(node)));
    // Its neighbour is named before anything moves: a node put beside itself would shift the places.
    const next = this.childNodes.slice(at).find((node) => !ready.includes(node)) || null;
    ready.forEach((node) => { Element.take(node); node.parentNode = this; });
    this.childNodes.splice(next ? this.childNodes.indexOf(next) : this.childNodes.length, 0, ...ready);
  }

  append(...nodes) { this.put(this.childNodes.length, nodes); }

  appendChild(node) { this.append(node); return node; }

  prepend(...nodes) { this.put(0, nodes); }

  before(...nodes) { this.parentNode.put(this.parentNode.childNodes.indexOf(this), nodes); }

  after(...nodes) { this.parentNode.put(this.parentNode.childNodes.indexOf(this) + 1, nodes); }

  replaceChildren(...nodes) {
    [...this.childNodes].forEach(Element.take);
    this.append(...nodes);
  }

  replaceWith(...nodes) {
    this.before(...nodes);
    Element.take(this);
  }

  remove() { Element.take(this); }

  get children() { return this.childNodes.filter((node) => node instanceof Element); }

  get childElementCount() { return this.children.length; }

  get firstChild() { return this.childNodes[0] || null; }

  get lastChild() { return this.childNodes[this.childNodes.length - 1] || null; }

  get firstElementChild() { return this.children[0] || null; }

  get lastElementChild() { return this.children[this.children.length - 1] || null; }

  beside(step) {
    const row = this.parentNode ? this.parentNode.children : [];
    return row[row.indexOf(this) + step] || null;
  }

  get previousElementSibling() { return this.beside(-1); }

  get nextElementSibling() { return this.beside(1); }

  contains(node) { return node === this || this.childNodes.some((one) => one === node || (one.contains && one.contains(node))); }

  get textContent() { return this.childNodes.map((node) => node.textContent).join(''); }

  set textContent(text) { this.replaceChildren(...(text === '' || text === null || text === undefined ? [] : [text])); }

  cloneNode(deep = false) {
    const copy = new Element(this.localName, this.ownerDocument);
    for (const [name, value] of this.attributes) copy.attributes.set(name, value);
    copy.hidden = this.hidden;
    if (deep) copy.append(...this.childNodes.map((node) => node.cloneNode(true)));
    return copy;
  }

  // --- a table's own parts ------------------------------------------------------------------------
  made(tag) {
    this.append(new Element(tag, this.ownerDocument));
    return this.lastChild;
  }

  createTHead() { return this.made('thead'); }

  createTBody() { return this.made('tbody'); }

  insertRow() { return this.made('tr'); }

  insertCell() { return this.made('td'); }

  // --- finding ----------------------------------------------------------------------------------
  /** Whether the element is what one step of a selector says: a tag, #id, .class, [name], [name="value"]. */
  is(step) {
    const parts = step.match(/^[\w-]+|#[\w-]+|\.[\w-]+|\[[^\]]+\]/g) || [];
    if (parts.join('') !== step) throw new Error(`this document does not know the selector ${step}`);
    return parts.every((part) => {
      if (part[0] === '#') return this.id === part.slice(1);
      if (part[0] === '.') return this.classList.contains(part.slice(1));
      if (part[0] !== '[') return this.localName === part;
      const [, name, value] = part.match(/^\[([\w-]+)(?:="((?:[^"\\]|\\.)*)")?\]$/);
      return value === undefined ? this.hasAttribute(name) : this.getAttribute(name) === value.replace(/\\(.)/g, '$1');
    });
  }

  matches(selector) {
    return selector.split(',').some((one) => {
      const steps = one.trim().split(/\s+/);
      if (!this.is(steps.pop())) return false;
      let above = this.parentNode;
      while (steps.length) {
        while (above && !above.is(steps[steps.length - 1])) above = above.parentNode;
        if (!above) return false;
        above = above.parentNode;
        steps.pop();
      }
      return true;
    });
  }

  closest(selector) {
    for (let node = this; node; node = node.parentNode) if (node.matches(selector)) return node;
    return null;
  }

  querySelectorAll(selector) {
    return this.children.flatMap((node) => [...(node.matches(selector) ? [node] : []), ...node.querySelectorAll(selector)]);
  }

  querySelector(selector) { return this.querySelectorAll(selector)[0] || null; }

  // --- what happens to it -------------------------------------------------------------------------
  addEventListener(kind, run) { this.listeners.set(kind, [...(this.listeners.get(kind) || []), run]); }

  removeEventListener(kind, run) { this.listeners.set(kind, (this.listeners.get(kind) || []).filter((one) => one !== run)); }

  /** An event goes up from the element to the document, the way a click does; one that only enters or leaves stays. */
  fire(kind, about = {}) {
    const event = { type: kind, target: this, stopped: false, prevented: false, button: 0, clientX: 0, clientY: 0, ...about,
                    preventDefault() { this.prevented = true; }, stopPropagation() { this.stopped = true; } };
    const up = !['pointerenter', 'pointerleave'].includes(kind);
    for (let node = this; node && !event.stopped; node = up ? node.parentNode || node.ownerDocument : null) {
      event.currentTarget = node;
      for (const run of node.listeners.get(kind) || []) run(event);
    }
    return event;
  }

  /** A click; one on the line of a fold also opens it, or shuts it again, as a browser does by itself: but not one on a button in that line. */
  click() {
    const event = this.fire('click');
    const line = this.closest('summary');
    const button = this.closest('button,a,input');
    if (line && !(button && line.contains(button)) && !event.prevented) line.parentNode.open = !line.parentNode.open;
    return event;
  }

  focus() { this.ownerDocument.activeElement = this; }

  blur() { this.ownerDocument.activeElement = null; }

  select() {}

  // --- how far down it has been read ----------------------------------------------------------------
  //: Where the beginning of a thing comes to when the page slips down: somewhere on the screen, not at its edge.
  static SLIPPED = -300;

  /**
   * Nothing is laid out here, but a test may have read a thing down to somewhere (Visit.scroll). Measured while it is empty it
   * loses that place, as in a browser: it has no length to be scrolled along, and the page over it slips down.
   */
  measured() {
    if (!this.childNodes.length) Object.assign(this, { down: 0, above: this.above > 0 ? Element.SLIPPED : this.above });
    return this;
  }

  get scrollTop() { return this.measured().down; }

  set scrollTop(to) { if (this.measured().childNodes.length) this.down = to; }

  scrollIntoView() { this.above = 0; }

  setPointerCapture() {}

  showModal() { this.open = true; }

  close() { this.open = false; this.fire('close'); }

  /** Only how far the beginning of a thing is above the edge of the screen. */
  getBoundingClientRect() {
    const top = -this.measured().above;
    return { x: 0, y: top, left: 0, top, width: 0, height: 0 };
  }

  get viewBox() {
    const [x, y, width, height] = (this.getAttribute('viewBox') || '0 0 0 0').split(/\s+/).map(Number);
    return { baseVal: { x, y, width, height } };
  }

  getContext() { return { putImageData() {}, drawImage() {} }; }

  /** A painted picture has no pixels here, only the fact that it was asked for. */
  toDataURL() { return 'data:,painted'; }
}

/** The html of a page as elements. It is ours and well formed; what is not is an error, not a guess. */
function parse(html, document) {
  const root = new Element('#document', document);
  let at = root;
  for (const [, comment, close, tag, rest, text] of html.matchAll(/(<!--[^]*?-->|<![^>]*>)|<\/([\w-]+)>|<([\w-]+)((?:\s+[\w-]+(?:="[^"]*")?)*)\s*\/?>|([^<]+)/g)) {
    if (comment) continue;
    if (close) {
      if (at.localName !== close) throw new Error(`</${close}> closes <${at.localName}>`);
      at = at.parentNode;
    } else if (tag) {
      const node = new Element(tag, document);
      for (const [, name, value] of rest.matchAll(/([\w-]+)(?:="([^"]*)")?/g)) node.setAttribute(name, value || '');
      node.hidden = node.hasAttribute('hidden');
      at.append(node);
      if (!VOID.has(tag)) at = node;
    } else if (text.trim()) {
      at.append(text);
    }
  }
  if (at !== root) throw new Error(`<${at.localName}> is never closed`);
  return root;
}

/**
 * Opens web/<name> and waits until it has drawn itself. `answers` are the server's, by "GET /api/map?lang=en"; a question
 * nobody has an answer for gets 404, one that is refused has `{refused, payload}` for its answer, and one with `{waits: true}`
 * waits until there is another; a page that has been shut (`document.over`) is not answered any more. One with `by` has an answer
 * for each value of that field of what was sent. `remembered` is what this browser kept from the last time, by its key; `search`
 * is what stands after the page's name in the address, "?device=…"; `now` is the hour the page takes for the present one, the real
 * one when it is not given. In a `hurry` nobody waits until it has drawn itself: what it asks for first may be what `waits`.
 *
 * What comes back: `run` runs a function of the test's inside the page, where the page's classes are and `page` is the page
 * itself; `asked` is every question the page asked, `sent` what it sent with them, `copied` what it put on the clipboard, `kept`
 * what this browser remembers by now; `unsaid` are the keys it said that no dictionary knows.
 */
async function open(name, answers, { remembered = {}, search = '', now = '', hurry = false } = {}) {
  const document = {};
  const root = parse(fs.readFileSync(path.join(WEB, name), 'utf8'), document);
  const find = (selector) => root.querySelector(selector);
  const kept = new Map(Object.entries(remembered));
  const frames = [];
  const asked = [];
  const sent = [];
  const copied = [];
  const unsaid = new Set();
  const place = (address) => Object.fromEntries(['href', 'pathname', 'search'].map((part) => [part, new URL(address, 'http://map.test/')[part]]));
  const location = place(name + search);
  Object.assign(document, {
    documentElement: find('html'), head: find('head'), body: find('body'), activeElement: null, listeners: new Map(),
    createElement: (tag) => new Element(tag, document), createElementNS: (_, tag) => new Element(tag, document),
    createTextNode: (text) => new Words(text), getElementById: (id) => find(`#${id}`), querySelector: find,
    querySelectorAll: (selector) => root.querySelectorAll(selector),
    addEventListener: (kind, run) => Element.prototype.addEventListener.call(document, kind, run),
  });
  const reply = (status, payload) => ({ ok: status < 400, status, json: async () => JSON.parse(payload), text: async () => payload });
  const context = vm.createContext({
    document, console, setTimeout, clearTimeout, URL, URLSearchParams, TextEncoder,
    CSS: { escape: (text) => text.replace(/[^\w-]/g, '\\$&') },
    ImageData: class { constructor(width, height) { Object.assign(this, { width, height, data: new Uint8ClampedArray(width * height * 4) }); } },
    localStorage: { getItem: (key) => (kept.has(key) ? kept.get(key) : null), setItem: (key, value) => kept.set(key, String(value)) },
    performance: { now: () => context.clock },
    requestAnimationFrame: (run) => frames.push(run), cancelAnimationFrame() { frames.length = 0; },
    matchMedia: () => ({ matches: false, addEventListener() {} }),
    addEventListener() {}, removeEventListener() {},
    getSelection: () => ({ isCollapsed: !document.selected }),
    location, history: { replaceState: (_, title, address) => Object.assign(location, place(address)) },
    navigator: { clipboard: { writeText: async (text) => { copied.push(text); } } },
    fetch: async (address, { method = 'GET', body } = {}) => {
      const line = `${method} /${String(address).replace(/^\//, '')}`;
      asked.push(line);
      if (body !== undefined) sent.push([line, JSON.parse(body)]);
      const given = () => {
        const all = Object.hasOwn(answers, line) ? answers[line] : undefined;
        return all && all.by ? all[JSON.parse(body)[all.by]] : all;
      };
      while ((given() || {}).waits) await new Promise((done) => { if (!document.over) setImmediate(done); });
      const answer = given();
      if (answer) return answer.refused ? reply(answer.refused, JSON.stringify(answer.payload)) : reply(200, JSON.stringify(answer));
      const file = path.join(WEB, String(address).split('?')[0]);
      return fs.existsSync(file) && fs.statSync(file).isFile() ? reply(200, fs.readFileSync(file, 'utf8')) : reply(404, '{"error":"not here"}');
    },
    clock: 0, frames, unsaid,
  });
  context.window = context;
  context.globalThis = context;
  // Every look at the global object of a context goes through the context's guard, and a painter looks there for Math at every pixel:
  // a page took two seconds to open. A name of the page's own is found at once.
  vm.runInContext('const { Math, Number, Array } = globalThis;', context);
  const scripts = root.querySelectorAll('script').map((node) => node.getAttribute('src'));
  for (const script of scripts) vm.runInContext(fs.readFileSync(path.join(WEB, script), 'utf8'), context, { filename: `web/${script}` });
  vm.runInContext(`{
    const say = Tongue.prototype.say;
    Tongue.prototype.say = function (key, parts) {
      if (this.words[key] === undefined && this.plain[key] === undefined) unsaid.add(key);
      return say.call(this, key, parts);
    };
  }`, context);
  if (now) vm.runInContext('(now) => { Page.today = () => now; }', context)(now);
  // The last script starts the page and keeps no name for it: its start is told to leave one.
  const [, Kind] = fs.readFileSync(path.join(WEB, scripts[scripts.length - 1]), 'utf8').match(/new (\w+)\(\)\.start\(\)/);
  const started = vm.runInContext(`new Promise((done, fail) => {
    const start = ${Kind}.prototype.start;
    ${Kind}.prototype.start = function () { globalThis.page = this; return start.call(this).then(done, fail); };
  })`, context);
  if (!hurry) await started;
  return { document, location, asked, sent, copied, kept, get unsaid() { return [...unsaid].sort(); },
           run: (check, ...given) => vm.runInContext(`(${check})`, context)(...given) };
}

module.exports = { open };
