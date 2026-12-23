'use strict';

/*
 * Where one may go and where one goes now, in short rows: a network by the pennant of its castle, its name, and one word at
 * the right — open or not. What goes the other way stands under the row and opens by a click.
 *
 * Nothing is worked out here. The map says who may go where (MapPage.reachOf) and where they go now (MapPage.trips); this is
 * how it is laid out.
 */

class Reach {
  static TONES = { home: 'good', 'home-most': 'good', open: 'good', most: 'good', port: 'good', shut: 'bad', only: 'half' };

  static rows(lines, page) {
    return lines.map((line) => Reach.row(line, page));
  }

  static row(line, page) {
    const but = line.but || [];
    return Rows.row({
      pic: page.sign(line.key), what: line.name, about: line.address, hint: Reach.meaning(line),
      how: say(`reach.short.${line.mark}`, { count: Reach.count(but) }), tone: Reach.TONES[line.mark],
      key: `to ${line.key}`, more: but.length ? Reach.list(but) : null,
    });
  }

  /** The word in full, and the rules that shut the way. */
  static meaning(line) {
    return [say(`reach.${line.mark}`), line.rules].filter(Boolean).join('\n');
  }

  /** How many exceptions there are. "for iPad 8" is none of them, it is the heading over its own. */
  static count(lines) {
    return lines.reduce((sum, line) => sum + (line.lines ? Reach.count(line.lines) : 1), 0);
  }

  static list(lines) {
    return Rows.node('ul', 'but', ...lines.map((line) => {
      if (line.lines) return Rows.node('li', 'theirs', line.label, Reach.list(line.lines));
      const noted = line.note && (line.note.text || line.note.save);
      const item = Rows.node('li', '', Icon.lamp(Reach.TONES[line.mark]), Rows.node('span', '', line.title, noted ? Reach.note(line.note) : ''));
      item.title = Reach.meaning(line);
      if (line.but && line.but.length) item.append(Reach.list(line.but));
      return item;
    }));
  }

  //: The longest note the server keeps: crates/server/src/desk.rs, Desk::NOTE_MOST.
  static NOTE_MOST = 200;

  /**
   * What a line is for, after the line: "— Vaultwarden". When the map may be changed from here, a pen writes or changes it in
   * place. A note once saved changes at once on every line that is kept under the same key, and Escape leaves it as it was.
   * `show` and `write` are of use to others too: write() brings out the field, as the pen does, and is there only with the pen.
   */
  static note(note) {
    const node = Rows.node('span', 'note');
    node.dataset.key = note.key;
    const show = (text) => {
      node.write = note.save ? () => write(text) : null;
      const pen = note.save && Rows.button('✎', () => node.write().focus(), 'pen');
      if (pen) {
        pen.title = say('reach.note.edit');
        pen.setAttribute('aria-label', say('reach.note.edit'));
      }
      node.replaceChildren(...[text && Rows.node('span', 'quiet', ` — ${text}`), pen && ' ', pen].filter(Boolean));
    };
    const write = (text) => {
      const field = document.createElement('input');
      Object.assign(field, { type: 'text', name: note.key, defaultValue: text, maxLength: Reach.NOTE_MOST, placeholder: say('reach.note.placeholder') });
      const send = async () => {
        field.disabled = true;
        save.disabled = true;
        const kept = await note.save(field.value.trim());
        if (kept === null) {
          field.disabled = false;
          save.disabled = false;
          return;
        }
        // On the page, not around this very line: a snapshot may have come meanwhile, and the leaf is told anew.
        for (const other of document.querySelectorAll('.note')) if (other.dataset.key === note.key) other.show(kept);
      };
      const save = Rows.button(say('save'), send);
      field.addEventListener('keydown', (event) => {
        if (event.key === 'Enter') send();
        if (event.key === 'Escape') show(text);
      });
      node.replaceChildren(Rows.node('span', 'naming', field, save));
      return field;
    };
    node.show = show;
    show(note.text);
    return node;
  }
}

/** Where a device goes right now. One place is one row, however many walks lead there; each walk is told in full under it. */
class Walks {
  //: So many places are seen at once: a computer may be talking to thirty.
  static SHOWN = 5;
  //: The ways of knowing a far end that are no fact about this moment.
  static UNSURE = ['memory', 'block'];

  constructor(page, device) {
    this.page = page;
    this.places = new Map();
    for (const trip of device.seats.flatMap((seat) => page.trips(seat.ip))) this.count(trip);
  }

  count(trip) {
    const { who, by } = this.page.farEnd(trip);
    const place = this.places.get(who) || { who, pic: this.picture(trip), many: 0, ways: new Set(), lines: [] };
    place.many += trip.count;
    place.ways.add(by);
    place.lines.push(this.page.walk(trip));
    this.places.set(who, place);
  }

  /** One of ours is known by its own picture, the router by his; everybody else is out there. */
  picture(trip) {
    const { world, sprites } = this.page;
    const ours = world.dweller(trip.to);
    if (ours) return sprites.icon(ours.kind);
    return trip.where === world.ends.router ? sprites.icon('router') : Icon.of('away');
  }

  /** A name known by a memory or a guess alone says so beside itself; one sure way among several is enough to say nothing. */
  static guess(ways) {
    return [...ways].every((by) => Walks.UNSURE.includes(by)) ? [...ways].map((by) => say(`houses.by.${by}`)).join(', ') : '';
  }

  rows() {
    const places = [...this.places.values()].sort((one, other) => other.many - one.many);
    return Rows.some(places.map(({ who, pic, many, ways, lines }) => Rows.row({
      pic, what: who, about: Walks.guess(ways), how: String(many), hint: lines.join('\n'), key: `now ${who}`, more: Rows.list(lines) })), Walks.SHOWN);
  }
}
