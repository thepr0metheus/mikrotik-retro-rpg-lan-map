'use strict';

/*
 * The book beside the map, with two bookmarks: the journal, open while nothing is chosen, and the details of what was chosen. One
 * lies open at a time, so a road's details never push the news out of the book, only turn the page.
 */

/**
 * What a reader has done to a leaf: what they have opened on it and what they are writing. A snapshot may come at any moment and the
 * leaf be told anew; this is taken off it before that and laid on the new one, so that nothing is swept out of anybody's hands. How
 * far they have read the browser keeps by itself, as long as the new leaf takes the place of the old one at once.
 */
class Reading {
  static through(leaf, nodes) {
    const mine = new Reading(leaf);
    leaf.replaceChildren(...nodes);
    mine.lay(leaf);
  }

  constructor(leaf) {
    this.open = new Set(Reading.folds(leaf).filter((fold) => fold.open).map((fold) => fold.dataset.fold));
    this.drafts = [...leaf.querySelectorAll('input')].map((field) => Reading.draft(leaf, field)).filter(({ held, changed }) => held || changed);
  }

  static folds(leaf) {
    return [...leaf.querySelectorAll('details')];
  }

  /** A field: whether the cursor stands in it, and whether it is no longer as it came. `order` is of use where a note is written: see field(). */
  static draft(leaf, field) {
    const { name, type, value, checked } = field;
    const ticks = type === 'checkbox';
    return { name, held: field === document.activeElement, changed: ticks ? checked !== field.defaultChecked : value !== field.defaultValue,
             now: ticks ? { checked } : { value }, at: ticks ? null : [field.selectionStart, field.selectionEnd],
             order: Reading.notes(leaf, name).indexOf(field.closest('.note')) };
  }

  /** The lines of a leaf with a note kept under one key: there may be several. */
  static notes(leaf, key) {
    return [...leaf.querySelectorAll('.note')].filter((note) => note.dataset.key === key);
  }

  /** The same field of the new leaf. A note has none until its pen is taken up, and no pen where it may not be changed any more. */
  static field(leaf, { name, order }) {
    const note = Reading.notes(leaf, name)[order];
    if (note) return note.write && note.write();
    return [...leaf.querySelectorAll('input')].find((field) => field.name === name);
  }

  lay(leaf) {
    for (const fold of Reading.folds(leaf)) if (this.open.has(fold.dataset.fold)) fold.open = true;
    for (const draft of this.drafts) {
      const field = Reading.field(leaf, draft);
      if (!field) continue;
      if (draft.changed) Object.assign(field, draft.now);
      if (!draft.held) continue;
      field.focus({ preventScroll: true });
      if (draft.at) field.setSelectionRange(...draft.at);
    }
  }
}

class Book {
  /**
   * What the details may lie open on, by its name, and how each is told from the world of now. A thing is kept by its key alone, for
   * it belongs to one snapshot and passes with it. An answer of false: there is no such thing in this one.
   */
  static TALES = {
    nothing: ({ details }) => details.wait(),
    device: ({ page }, key) => page.tellDevice(key),
    castle: ({ page }, key) => page.tellCastle(key),
    roads: ({ page }, key) => page.tellRoads(key),
    shut: ({ page }, key) => page.tellShut(key),
    router: ({ details }) => details.router(),
    gate: ({ page }) => page.tellGate(),
    sea: ({ page }) => page.tellSea(),
    found: ({ page }, asked) => page.tellFound(asked),
    finding: ({ journal }, kind) => journal.tellFinding(kind),
    notes: ({ journal }) => journal.tellNotes(),
    watchers: ({ page }) => page.tellWatchers(),
  };

  constructor(page) {
    this.page = page;
    this.marks = [...document.querySelectorAll('.bookmark')];
    this.leaves = Object.fromEntries(this.marks.map((mark) => [mark.dataset.open, document.getElementById(mark.dataset.open)]));
    for (const mark of this.marks) mark.addEventListener('click', () => this.open(mark.dataset.open));
    this.badge = document.getElementById('fresh');
    this.journal = new Journal(page);
    this.details = new Details(page, this.leaves.details);
    Object.assign(this, { tale: 'nothing', key: '' });
    this.open('journal');
  }

  open(name) {
    for (const mark of this.marks) {
      const here = mark.dataset.open === name;
      if (here) mark.setAttribute('aria-current', 'true');
      else mark.removeAttribute('aria-current');
      this.leaves[mark.dataset.open].hidden = !here;
    }
  }

  /** Whether the details lie open on this very thing. */
  tells(tale, key = '') {
    return this.tale === tale && this.key === key;
  }

  /**
   * Opens the details on something. What is new is read from its beginning, and on a phone, where the page is one long ribbon, that
   * beginning must not be left above the edge. The same thing asked for again stays where it was being read.
   */
  tell(tale, key = '') {
    const again = this.tells(tale, key);
    Object.assign(this, { tale, key });
    this.open('details');
    if (!again) this.details.turn();
    this.retell();
    if (!again && this.leaves.details.getBoundingClientRect().top < 0) this.leaves.details.scrollIntoView();
  }

  /**
   * The world is another one — a fresh snapshot, an old one, another language, a name just saved — and what lies open is told
   * anew. When it is gone it is put away, and that is said: somebody was reading it, or writing on it. What was gone before it
   * could be told, a road from a menu that had long been open, was read by nobody.
   */
  retell() {
    if (Book.TALES[this.tale](this, this.key) !== false) return;
    const what = this.details.title();
    this.page.forget();
    if (what) this.page.warn(say('details.gone', { what }));
  }

  /** Nothing is chosen any more: the journal lies open again. */
  idle() {
    Object.assign(this, { tale: 'nothing', key: '' });
    this.retell();
    this.open('journal');
  }

  /** A snapshot has come, or the settings have: the journal is written anew. The bookmark counts the news. With no map at all it says why. */
  write(refusal) {
    const { world } = this.page;
    Reading.through(this.leaves.journal, world ? this.journal.nodes() : [Rows.words(Journal.nothing(refusal), 'quiet')]);
    const fresh = world ? this.journal.fresh() : 0;
    this.badge.textContent = fresh ? String(fresh) : '';
    this.badge.hidden = !fresh;
  }
}
