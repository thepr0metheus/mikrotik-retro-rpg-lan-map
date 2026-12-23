'use strict';

/*
 * What every page of the map shares: its dress, a viewer's habits, the language picker and the line of trouble.
 *
 * The map is a Page with a start of its own, for it has far more to wire up; the pages around it are Scenes (scene.js).
 */

class Page {
  /** What a page puts on before anything is asked: the theme, the wood and the parchment, the bar and its ways. */
  dress() {
    this.theme();
    Material.dress();
    Bar.dress();
    document.getElementById('theme').addEventListener('click', () => this.flip());
    // A click that ends a selection puts nothing away: what could not be copied is being taken by hand.
    document.getElementById('trouble').addEventListener('click', () => { if (window.getSelection().isCollapsed) this.warn(''); });
  }

  /** The devices' own pictures. There is no page to draw without them, and it says so. */
  async pictures() {
    try {
      this.sprites = await Sheet.load();
    } catch (err) {
      this.warn(say('sprites.failed', { why: err.message }));
      this.when('');
    }
    return Boolean(this.sprites);
  }

  /**
   * The language picker, filled by whatever lies in web/lang: a new file is a new choice.
   *
   * Switching asks the server again rather than redrawing what is already here. Half of what
   * a page shows is said by the server, and the two halves must never end up in different
   * languages.
   */
  async languages() {
    const picker = document.getElementById('tongue');
    const shelf = await Tongue.shelf();
    picker.replaceChildren(...shelf.map((one) => Object.assign(document.createElement('option'),
                                                               { value: one.code, textContent: one.name })));
    picker.value = tongue.code;
    picker.hidden = shelf.length < 2;
    picker.previousElementSibling.hidden = shelf.length < 2;
    picker.addEventListener('change', async (event) => {
      Tongue.remember(event.target.value);
      await Tongue.start(event.target.value);
      await this.retell();
    });
  }

  /** What a page does once it speaks another language: asks the server again. */
  async retell() {
    await this.load();
  }

  /** A dark theme is a viewer's habit, and lives in their own browser. */
  theme() {
    document.documentElement.dataset.theme = Page.remembered('theme', 'light');
  }

  flip() {
    const dark = document.documentElement.dataset.theme !== 'dark';
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    Page.remember('theme', dark ? 'dark' : 'light');
  }

  /** A line of trouble over the page; a click puts it away. Empty clears it: nothing is wrong any more. */
  warn(words) {
    const box = document.getElementById('trouble');
    box.textContent = words;
    box.hidden = !words;
  }

  /** What the bar says of the hour of the snapshot. With none there it says nothing, and by no means that it is still being read. */
  when(words) {
    const box = document.getElementById('when');
    box.textContent = words;
    box.hidden = !words;
  }

  /** A viewer's small habits live in their own browser: nobody else has a use for them. */
  static remembered(name, fallback) {
    try {
      return window.localStorage.getItem(`lan-map.${name}`) || fallback;
    } catch (err) {
      return fallback;
    }
  }

  static remember(name, value) {
    try {
      window.localStorage.setItem(`lan-map.${name}`, value);
    } catch (err) {
      // a private window, or storage refused: the choice simply will not be remembered
    }
  }

  /**
   * A snapshot by its hour, UTC, and by its day, unless that is the day of the `other` one it is told beside: "20:03" alone
   * would be taken for today's.
   */
  static moment(taken, other = '') {
    const clock = taken.slice(11, 16);
    if (taken.slice(0, 10) === other.slice(0, 10)) return clock;
    const day = new Date(`${taken.slice(0, 10)}T12:00:00Z`).toLocaleDateString(tongue.code, { day: '2-digit', month: '2-digit', timeZone: 'UTC' });
    return `${day}, ${clock}`;
  }

  static today() {
    return new Date().toISOString();
  }

  /** The same in a line of words, with its day unless it is today's. */
  static clock(taken) {
    return `${Page.moment(taken, Page.today())} UTC`;
  }
}
