'use strict';

/*
 * The pages around the map: the same bar, somebody who tells — with the picture of the stand that leads here — and under them
 * what there is to tell. A page says what it asks the server and what it makes of the answer; everything else is here.
 */

class Scene extends Page {
  //: What a page is drawn with when the map does not answer: all it knows itself, only with no faces and no colours.
  static NOWHERE = { devices: [], segments: [], gate: { doors: [] } };

  async start() {
    this.dress();
    if (!await this.pictures()) return;
    await this.languages();
    await this.load();
  }

  /** The page's own question to the server; the answer is `this.answer`. */
  async ask() {
    throw new Error('every page asks for itself');
  }

  /** What stands under the bar, once the answer is there. `face` is the portrait of whoever tells it. */
  nodes() {
    throw new Error('every page draws itself');
  }

  /** It is the map that knows whose an address is, what picture they have and what colour their network is. */
  async map() {
    return Api.request('GET', `/api/map?lang=${tongue.code}`);
  }

  async load() {
    const [own, map] = await Promise.allSettled([this.ask(), this.map()]);
    if (own.status === 'rejected') {
      this.warn(own.reason.message);
      this.tellTime();
      return;
    }
    this.answer = own.value;
    this.world = new World(map.status === 'fulfilled' ? map.value : Scene.NOWHERE);
    // With no snapshot at all both have one and the same reason, and the page is already saying it.
    this.warn(map.status === 'rejected' && !this.answer.missing ? map.reason.message : '');
    this.tellTime();
    this.draw();
  }

  draw() {
    const { Kind } = Bar.here();
    document.getElementById('scene').replaceChildren(...this.nodes(Portrait.stand(Kind)).flat().filter(Boolean));
  }

  /** When the snapshot behind the page was taken. What is not from a snapshot has no such hour, nor has a page with no answer. */
  tellTime() {
    const { taken } = this.answer || {};
    this.when(taken ? say('bar.taken', { time: Page.clock(taken) }) : '');
  }

  /**
   * What most of the values are: it is said once for them all, and a line says only how it differs. Most is more than half;
   * nothing when no value is that common, and one value alone is no "most".
   */
  static usual(values) {
    const many = new Map();
    for (const value of values) many.set(value, (many.get(value) || 0) + 1);
    const [value, count] = [...many].sort((one, other) => other[1] - one[1])[0] || ['', 0];
    return count > 1 && count * 2 > values.length ? value : '';
  }

  /** A day in words: "5 October", and with its year when that is not this one: last year's 28 December is not next week's. */
  static day(stamp) {
    const year = stamp.slice(0, 4) === Page.today().slice(0, 4) ? {} : { year: 'numeric' };
    return new Date(`${stamp.slice(0, 10)}T12:00:00Z`).toLocaleDateString(tongue.code, { day: 'numeric', month: 'long', ...year, timeZone: 'UTC' });
  }
}

/**
 * A window over a page: one leaf, whole. It is closed by its cross, by Escape and by a click beside it; while something is half
 * written in it, by its cross alone, so that a slip of the hand does not lose it.
 */
class Pane {
  constructor() {
    this.leaf = Rows.node('div', 'leaf');
    this.box = Rows.node('dialog', 'pane', this.leaf);
    this.box.addEventListener('click', (event) => {
      if (event.target === this.box && !this.busy()) this.box.close();
    });
    const keep = (event) => { if (this.busy()) event.preventDefault(); };
    this.box.addEventListener('cancel', keep);
    // `cancel` alone will not do: Chrome lets a window refuse it once, and the second Escape shuts it all the same. So the key is stopped.
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && this.box.open) keep(event);
    });
    this.box.addEventListener('close', () => this.left());
    document.body.append(this.box);
  }

  /**
   * Shows a leaf, in place of the one that is open if there is one. `left` is told when the window is closed; `busy` says whether
   * something is half written.
   */
  show(leaf, { left = () => {}, busy = () => false } = {}) {
    Object.assign(this, { left, busy });
    this.leaf.replaceChildren(...Rows.leaf({ ...leaf, close: () => this.box.close() }));
    if (!this.box.open) this.box.showModal();
    this.box.scrollTop = 0;
  }
}
