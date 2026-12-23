'use strict';

/*
 * A machine's card: every line somebody wrote down of it, and the form to write another.
 *
 * What a card may hold the server names in /api/specs: the keys, kinds and limits live in one place, crates/rules/src/specs.rs,
 * and the values come from it in words, in the page's language. The page decides nothing: an empty field wipes its line, and the
 * server says why it refuses.
 */

/** An amount in the largest unit it reaches, as the server's own words have it: 4 TB, not 4000 GB. */
class Amount {
  /** The unit: its name, and how many of the smallest it holds. */
  static unit(value, units) {
    return [...units].reverse().find(([, many]) => value >= many) || units[0];
  }

  static told(value, units) {
    const [name, many] = Amount.unit(value, units);
    return `${(value / many).toLocaleString(tongue.code, { maximumFractionDigits: 1 })}\u00a0${say(`specs.unit.${name}`)}`;
  }
}

/** The card open in the window over the page. */
class Card {
  //: So many letters fit half the window in two lines; a longer value gets the whole of its width.
  static HALF = 44;

  constructor(page, entry) {
    Object.assign(this, { page, entry });
    this.form = new CardForm(page.answer, entry, () => page.written());
    // With nothing written yet there is only the form to show.
    this.form.node.hidden = Boolean(entry.specs);
    this.news = Rows.words('', 'quiet');
    this.news.hidden = true;
  }

  static name(entry) {
    return entry.name || say('specs.nameless');
  }

  static where(entry) {
    return entry.addresses.length ? entry.addresses.join(', ') : say('specs.device.absent');
  }

  static lamp(entry) {
    return Icon.lamp(entry.online ? 'good' : 'off');
  }

  /** The day a line was last written or checked; the whole of its stamp, and who wrote it, under the pointer. */
  static day(date) {
    return Object.assign(Rows.node('span', 'day', date.day), { title: date.told });
  }

  /** What two cards of one machine have in common: at home and over the VPN it has two addresses, and one name and one model. */
  static same({ name, specs, device }) {
    // With no name or no model written nobody can tell that two are one, however alike.
    return name && specs && specs.model ? `${name}\n${specs.model}` : device;
  }

  leaf() {
    const { page, entry } = this;
    const change = Rows.button(say('specs.change'), () => { this.form.node.hidden = !this.form.node.hidden; });
    const twins = page.answer.devices.filter((one) => one !== entry && Card.same(one) === Card.same(entry))
      .map((one) => Rows.button(say('specs.twin', { where: Card.where(one) }), () => page.choose(one.device)));
    return {
      face: page.portrait(entry), title: Card.name(entry),
      under: [Rows.node('p', 'seat', Card.lamp(entry), Rows.node('b', '', Card.where(entry)), Rows.node('small', '', say(entry.online ? 'device.online' : 'device.offline')))],
      tools: entry.specs ? [change, ...twins] : [],
      parts: [this.news, ...(entry.specs ? this.facts() : [Rows.words(say('specs.blank'), 'quiet')]), this.form.node],
    };
  }

  /**
   * Every line written. The day most of them share is said once at the foot; a line says its own only when it is another. One
   * written before lines had days comes from the server with words for that instead of a day.
   */
  facts() {
    const { cells, dates } = this.entry;
    const lines = this.page.answer.fields.filter(({ key }) => cells[key]).map(({ key }) => ({ key, date: dates[key] }));
    const usual = Scene.usual(lines.map(({ date }) => date.day));
    const rows = lines.map(({ key, date }) => {
      const value = Array.isArray(cells[key]) ? cells[key].join('\n') : cells[key];
      const said = Rows.node('dd', '', value);
      said.title = date.told;
      if (date.day !== usual) said.append(' ', Card.day(date));
      return Rows.node('div', value.length > Card.HALF || value.includes('\n') ? 'fact-of wide' : 'fact-of', Rows.node('dt', '', say(`specs.label.${key}`)), said);
    });
    return [Rows.node('dl', 'facts', ...rows), Rows.words(Card.written(cells.written, usual), 'quiet')];
  }

  /**
   * The foot of a card: the last change, by its stamp, which begins with its day. When most of the lines are of another day, that
   * day is named first: one line put right must not make the whole card look freshly checked. A card put into the file by hand may
   * have no stamp.
   */
  static written(when, usual) {
    if (!when) return say('specs.written.unknown');
    if (!usual) return say('specs.written.last', { when });
    if (when.startsWith(usual)) return say('specs.written', { when });
    return usual === say('specs.undated.day') ? say('specs.written.undated', { when }) : say('specs.written.most', { day: usual, when });
  }

  /** A word on what has just been done, over the card. */
  tell(words) {
    this.news.textContent = words;
    this.news.hidden = !words;
  }
}

/**
 * The form, built from the fields the server names. Each line's label carries the day it was last written, so a stale one is
 * seen before it is trusted.
 */
class CardForm {
  constructor(answer, entry, kept) {
    Object.assign(this, { answer, entry, kept });
    this.save = Object.assign(Rows.node('button', '', say('specs.save')), { type: 'submit' });
    this.status = Rows.node('span', 'quiet');
    this.node = Rows.node('form', 'form', Rows.words(say('specs.hint'), 'quiet'), Rows.node('div', 'lines', ...this.lines()),
                          Rows.node('div', 'keep', this.save, this.status));
    this.node.addEventListener('submit', (event) => {
      event.preventDefault();
      this.keep();
    });
  }

  lines() {
    const { name, specs, dates } = this.entry;
    const card = specs || {};
    return [CardForm.input({ key: 'name', kind: 'text', most: this.answer.name_most }, name),
            ...this.answer.fields.map((field) => (field.kind === 'rows' ? CardForm.rows(field, card[field.key] || [], dates[field.key])
              : CardForm.input(field, card[field.key], dates[field.key])))];
  }

  static label(field, date) {
    return Rows.node('span', 'label', say(`specs.label.${field.key}`), date && ' ', date && Card.day(date));
  }

  static input(field, value, date) {
    const box = Rows.node(field.kind === 'long' ? 'textarea' : 'input');
    box.setAttribute('name', field.key);
    if (field.kind === 'count' || field.kind === 'number') {
      Object.assign(box, { type: 'number', min: field.kind === 'count' ? 1 : 0, max: field.most, step: field.kind === 'count' ? 1 : 'any' });
    } else {
      box.maxLength = field.most;
      if (field.kind === 'long') box.rows = 3;
    }
    const example = `specs.example.${field.key}`;
    if (tongue.has(example)) box.placeholder = say(example);
    box.value = value === undefined || value === null ? '' : String(value);
    return Rows.node('label', field.kind === 'long' ? 'line wide' : 'line', CardForm.label(field, date), box);
  }

  /** A list line — disks, network adapters — is rows: a number in a unit, and what the thing is. */
  static rows(field, values, date) {
    const rows = Rows.node('div', '', ...values.map((one) => CardForm.row(field, one)));
    const add = Rows.button(say(`specs.add.${field.key}`), () => rows.append(CardForm.row(field, {})));
    const part = Rows.node('div', 'line wide', CardForm.label(field, date), rows, add);
    part.dataset.rows = field.key;
    return part;
  }

  /** One row. The number is shown in the largest unit it reaches, and is sent back in the smallest, the one the card keeps. */
  static row(field, one) {
    const { number, text, text_most: most, units } = field.row;
    const value = one[number];
    const [, times] = Amount.unit(value, units);
    const amount = Object.assign(Rows.node('input', 'number'), {
      type: 'number', min: 0, step: 'any', placeholder: say(`specs.row.${field.key}.number`), value: value ? String(value / times) : '',
    });
    const unit = Rows.node('select', 'unit', ...units.map(([name, many]) => Object.assign(Rows.node('option', '', say(`specs.unit.${name}`)), { value: String(many) })));
    unit.value = String(times);
    const words = Object.assign(Rows.node('input', 'text'), { maxLength: most, placeholder: say(`specs.row.${field.key}.text`), value: one[text] || '' });
    const row = Rows.node('div', 'item', amount, unit, words, Rows.button(say('specs.row.remove'), () => row.remove()));
    return row;
  }

  /**
   * The form as the server takes it: only the lines that changed, an emptied one to wipe it.
   * A line sent is dated anew, so a line left as it was is not sent: saving one fix must not
   * make the rest of the card look freshly checked. The name goes only when it changed too:
   * from a network that may not move things it would be refused.
   */
  body() {
    const { entry } = this;
    const body = { device: entry.device };
    const name = this.box('name').value.trim();
    if (name !== entry.name) body.name = name;
    const kept = entry.specs || {};
    for (const field of this.answer.fields) {
      const value = this.read(field);
      // As the card keeps it: rows with their words left out when empty, as the server leaves them.
      const was = kept[field.key] === undefined ? (field.kind === 'rows' ? [] : field.kind === 'text' || field.kind === 'long' ? '' : null)
        : kept[field.key];
      if (JSON.stringify(value) !== JSON.stringify(was)) body[field.key] = value;
    }
    return body;
  }

  box(key) {
    return this.node.querySelector(`[name="${key}"]`);
  }

  /** One field of the form as the server takes it: text, a number or nothing, rows. */
  read(field) {
    if (field.kind === 'rows') {
      const { number, text } = field.row;
      return [...this.node.querySelectorAll(`[data-rows="${field.key}"] .item`)].map((row) => {
        const amount = row.querySelector('.number').value.trim();
        const words = row.querySelector('.text').value.trim();
        // Kept to thousandths, as the server keeps it: 16.1 TB is 16100 GB, not 16100.000000000002.
        const kept = Math.round(Number(amount) * Number(row.querySelector('.unit').value) * 1000) / 1000;
        return amount === '' ? null : { [number]: kept, ...(words ? { [text]: words } : {}) };
      }).filter((one) => one !== null);
    }
    const value = this.box(field.key).value.trim();
    return field.kind === 'count' || field.kind === 'number' ? (value === '' ? null : Number(value)) : value;
  }

  /** Whether anything in the form is not as the card has it: what goes to the server is then more than whose card it is. */
  changed() {
    return Object.keys(this.body()).length > 1;
  }

  async keep() {
    if (!this.changed()) {
      this.status.textContent = say('specs.unchanged');
      return;
    }
    this.save.disabled = true;
    this.status.textContent = say('specs.saving');
    try {
      await Api.request('PUT', '/api/specs', this.body());
      this.status.textContent = '';
    } catch (err) {
      this.status.textContent = err.message;
      return;
    } finally {
      this.save.disabled = false;
    }
    await this.kept();
  }
}
