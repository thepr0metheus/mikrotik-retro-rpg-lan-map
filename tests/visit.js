'use strict';

/*
 * A visitor of the map's pages with no browser: he opens one, does what the test tells him — a click, a word typed — and reads what is
 * there to see. tests/visitor.py sends him, a visit a line, and tells what a step may be.
 */

const readline = require('readline');
const { open } = require('./browser.js');

/** Whether an element is there to be seen: neither it nor what it lies in is hidden, a window is open, and so is a fold, but for its line. */
function seen(node) {
  for (let [one, inner] = [node, null]; one; [one, inner] = [one.parentNode, one]) {
    const shut = (one.localName === 'dialog' || (one.localName === 'details' && inner && inner.localName !== 'summary')) && !one.open;
    if (one.hidden || shut) return false;
  }
  return true;
}

/** What an element says, a space between its parts: two lines of a row are not one word. A shut fold says its line; `folded` asks for the rest. */
function said(node, { folded = false } = {}) {
  const parts = (one) => one.childNodes.filter((part) => folded || one.open || one.localName !== 'details' || part.localName === 'summary');
  const words = (one) => (one.childNodes ? (one.hidden ? '' : parts(one).map(words).join(' ')) : one.text);
  return words(node).replace(/\s+/g, ' ').trim();
}

class Visit {
  constructor(opened, answers) {
    Object.assign(this, { opened, answers });
    this.found = [];
    this.refused = false;
  }

  all(css) {
    return this.opened.document.querySelectorAll(css).filter(seen);
  }

  one(css, words = '') {
    const node = this.all(css).find((one) => said(one).includes(words));
    if (!node) throw new Error(`nobody sees ${css}${words && ` with "${words}"`}; there is ${JSON.stringify(this.said(css))}`);
    return node;
  }

  said(css) { return this.all(css).map((node) => said(node)); }

  read(css) { this.found.push(this.said(css)); }

  /** What is written in a field, or ticked, is no attribute of it: that is only what it came with. */
  get(css, name) {
    const now = ['value', 'checked'].includes(name);
    this.found.push(this.all(css).map((node) => (now ? node[name] : node.getAttribute(name) ?? node[name] ?? null)));
  }

  /** The field the cursor stands in, by its name; nothing when it stands in none. */
  cursor() {
    const { activeElement } = this.opened.document;
    this.found.push(activeElement ? activeElement.name : '');
  }

  click(css, words) { this.one(css, words).click(); }

  /** Two clicks before anything could be answered. What lies under the pointer may be another by the second. */
  double(css, words) {
    this.click(css, words);
    this.click(css, words);
  }

  /** The pen of a line among others. */
  pen(css, words) { this.one(css, words).querySelector('.pen').click(); }

  /** The right button: the menu of a thing. */
  menu(css) { this.one(css).fire('contextmenu'); }

  /** The words in a thing are being selected, or are no more. */
  select(on) { this.opened.document.selected = on; }

  submit(css) { this.one(css).fire('submit'); }

  type(css, value) {
    this.one(css).focus();
    this.one(css).value = value;
    this.one(css).setSelectionRange(value.length, value.length);
    this.one(css).fire('input');
  }

  pick(css, value) {
    this.one(css).value = value;
    this.one(css).fire('change');
  }

  /** A tick stands in its label, and it is the label one reads. */
  tick(css, words, on) {
    const tick = this.one(css, words).querySelector('input');
    tick.checked = on;
    tick.fire('change');
  }

  /** So far down it has been read: by a computer the thing itself is scrolled, on a phone the whole page is. */
  scroll(css, to) { Object.assign(this.one(css), { down: to, above: to }); }

  /** A key pressed while a field is being written. */
  press(css, key) { this.one(css).fire('keydown', { key }); }

  /** Escape as Chrome has it: the page hears the key, and unless it stops it, an open window is asked to shut. */
  escape() {
    const [window] = this.all('dialog');
    if (!(window || this.opened.document.body).fire('keydown', { key: 'Escape' }).prevented && window) this.back();
  }

  /** A phone's own way back: an open window is asked to shut with no key pressed. It may refuse once, and is shut the second time. */
  back() {
    const window = this.one('dialog');
    if (!window.fire('cancel').prevented || this.refused) window.close();
    this.refused = true;
  }

  /** From now on the server says something else. */
  answer(line, payload) { this.answers[line] = payload; }

  /** Everything the page has asked for is answered, and drawn. */
  async settle() {
    for (let turn = 0; turn < 24; turn += 1) await new Promise((done) => { setImmediate(done); });
  }

  async walk(steps) {
    await this.settle();
    for (const [step, ...about] of steps) {
      this[step](...about);
      await this.settle();
    }
    const { document, location, asked, sent, copied, kept, unsaid } = this.opened;
    return { found: this.found, everything: said(document.body, { folded: true }), trouble: this.said('#trouble').join(), search: location.search,
             asked, sent, copied, kept: Object.fromEntries(kept), unsaid };
  }
}

async function visit({ page, answers, steps, ...about }) {
  const opened = await open(page, answers, about);
  try {
    return await new Visit(opened, answers).walk(steps);
  } finally {
    opened.document.over = true;
  }
}

(async () => {
  for await (const line of readline.createInterface({ input: process.stdin })) {
    const told = await visit(JSON.parse(line)).catch((error) => ({ error: error.stack }));
    process.stdout.write(`${JSON.stringify(told)}\n`);
  }
})();
