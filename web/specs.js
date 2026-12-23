'use strict';

/*
 * The page of cards: what each machine at home is made of, written by the owner or an agent.
 *
 * A card tells the main of a machine, and opens over the page as a whole, to be read or written. The same cards stand in one
 * table when they are to be compared: a row for each device, a column for each line a card may hold. The cells come from the
 * server, in the page's language, and so do the fields: see card.js.
 */

class SpecsPage extends Scene {
  constructor() {
    super();
    this.pane = new Pane();
    //: Whether the cards stand in one table now.
    this.tabled = false;
  }

  async ask() {
    return Api.request('GET', `/api/specs?lang=${tongue.code}`);
  }

  nodes(face) {
    const other = Rows.button(say(this.tabled ? 'specs.as-cards' : 'specs.as-table'), () => {
      this.tabled = !this.tabled;
      this.draw();
    });
    return new (this.tabled ? CardTable : Heroes)(this).nodes(face, [other]);
  }

  /** The card named in the address opens by itself: that is how the map's details lead here. */
  draw() {
    super.draw();
    const entry = this.entry(this.asked());
    if (entry) this.open(entry);
  }

  /** The device whose card is open, by the address of the page: it is kept nowhere else, so what is open can be sent as a link. */
  asked() {
    return new URLSearchParams(window.location.search).get('device');
  }

  entry(key) {
    return this.answer.devices.find((one) => one.device === key);
  }

  choose(key) {
    const address = new URL(window.location.href);
    if (key) address.searchParams.set('device', key);
    else address.searchParams.delete('device');
    window.history.replaceState(null, '', address.pathname + address.search);
    if (key) this.open(this.entry(key));
  }

  open(entry) {
    this.card = new Card(this, entry);
    this.pane.show(this.card.leaf(), { left: () => this.choose(''), busy: () => this.card.form.changed() });
  }

  portrait(entry) {
    return Portrait.framed(this.sprites.icon(entry.kind, 5), this.world.colour(entry.addresses[0]));
  }

  /** Everything is asked anew, and the open card with it: what is shown is what the server kept. */
  async written() {
    await this.load();
    this.card.tell(say('specs.saved'));
  }
}

/** Every device in one table: the cards first, and after the lines of a card, who wrote it. A click on a row opens its card. */
class CardTable {
  constructor(page) {
    this.page = page;
    this.columns = [...page.answer.fields, { key: 'written', kind: 'text' }];
  }

  nodes(face, tools) {
    const head = Rows.node('tr', '', Rows.node('th', '', say('specs.label.device')), ...this.columns.map(({ key }) => Rows.node('th', '', say(`specs.label.${key}`))));
    return [
      Rows.node('div', 'lead', Rows.speaker(face, say('specs.table.lead')), ...tools),
      Rows.node('div', 'sheet-box', Rows.node('table', 'sheet', Rows.node('thead', '', head), Rows.node('tbody', '', ...this.page.answer.devices.map((one) => this.row(one))))),
    ];
  }

  row(entry) {
    const row = Rows.node('tr', entry.specs ? '' : 'bare', Rows.node('th', '', Card.name(entry), Rows.node('span', 'quiet', Card.where(entry))),
                          ...this.columns.map(({ key, kind }) => CardTable.cell(entry.cells[key], kind, entry.dates[key])));
    row.addEventListener('click', () => this.page.choose(entry.device));
    return row;
  }

  /**
   * A cell as the server told it: a list line gives a line of the cell to each of its rows, and
   * under the value stands the day the line was last written or checked. Empty is a line nobody wrote.
   */
  static cell(value, kind, date) {
    return Rows.node('td', kind, Array.isArray(value) ? value.join('\n') : value, date && Card.day(date));
  }
}

// Words first: nothing may be drawn before the page knows the language it speaks.
Tongue.start().then(() => new SpecsPage().start());
