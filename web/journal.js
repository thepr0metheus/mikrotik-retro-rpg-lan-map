'use strict';

/*
 * The journal: what is new since the last snapshot, what is worth a look, and what is good to know. It stands open in the book
 * while nothing on the map is chosen.
 */

class Journal {
  /**
   * The findings by the kinds the server names: the sign, where they stand, and what they are counted in. Of rules the
   * server makes one finding for all of them, so there it is the rules that are counted.
   */
  static KINDS = {
    'no-rule': { icon: 'heed', shelf: 'check', unit: 'road' },
    mossy: { icon: 'moss', shelf: 'check', unit: 'road' },
    'dead-rule': { icon: 'sleep', shelf: 'check', unit: 'rule' },
    'switched-off': { icon: 'lever', shelf: 'check', unit: 'rule' },
    'nobody-rule': { icon: 'blank', shelf: 'check', unit: 'rule' },
    puzzle: { icon: 'rune', shelf: 'check', unit: 'rule' },
    renamed: { icon: 'mask', shelf: 'info', unit: 'road' },
  };
  //: A kind this page does not know is not passed over: it stands among those worth a look.
  static OTHER = { icon: 'heed', shelf: 'check', unit: 'road' };

  //: So many pieces of news are seen at once: after a power cut every device at home would have come back.
  static MOST = 6;

  constructor(page) {
    this.page = page;
  }

  static kind(name) {
    return Journal.KINDS[name] || Journal.OTHER;
  }

  /** Why there is nothing to tell. That there is no snapshot yet is the server's 503 alone; any other refusal has a reason of its own. */
  static nothing({ status, message }) {
    return status === 503 ? say('journal.nothing') : say('journal.refused', { why: message });
  }

  nodes() {
    return [
      Rows.speaker(Portrait.guardian(), this.speech()),
      ...this.newsRows(),
      Rows.part(say('journal.check'), ...this.rows('check')),
      Rows.part(say('journal.info'), ...this.rows('info')),
    ];
  }

  // --- what is new ------------------------------------------------------------------------------
  /** What changed, by kinds: "back on the network" once, and under it everybody who is back. None when there was nothing to compare with. */
  news() {
    const heaps = new Map();
    for (const one of this.page.world.changes.news) heaps.set(one.kind, [...(heaps.get(one.kind) || []), one]);
    return [...heaps].map(([kind, list]) => ({ kind, list }));
  }

  /** How many pieces of news there are: fewer rows than that may be in sight. */
  fresh() {
    return this.news().reduce((sum, { list }) => sum + list.length, 0);
  }

  /** The news in a sentence, for the Guardian to say. An old snapshot is said to be one before anything else. */
  speech() {
    const { world } = this.page;
    return [world.past ? say('journal.past', { when: Page.moment(world.taken) }) : '', this.since()].filter(Boolean).join(' ');
  }

  since() {
    const { changes, taken } = this.page.world;
    // Nothing to compare with is not "nothing has changed".
    if (!changes.before) return say('journal.first');
    const news = this.news();
    if (!news.length) return say('journal.same');
    return say('journal.since', { when: Page.moment(changes.before, taken),
                                  what: news.map(({ kind, list }) => `${say(`news.${kind}`)}\u00a0—\u00a0${list.length}`).join(', ') });
  }

  /** Every piece of news on a row of its own. While they are all of one kind, the Guardian has said it, and the rows need not. */
  newsRows() {
    const news = this.news();
    const kinds = news.length > 1;
    return Rows.some(news.flatMap(({ kind, list }) => list.map((one) => this.newsRow(one, kinds ? say(`news.one.${kind}`) : ''))), Journal.MOST);
  }

  /** A device that is still on the map has its picture there and is a way to it. One that is gone, a network, a rule are words. */
  newsRow({ what, device: key }, happened) {
    const { world, sprites } = this.page;
    const device = key && world.device(key);
    if (!device) return Rows.row({ pic: Icon.of('heed'), what, about: happened });
    const seat = Details.seat(device);
    return Rows.row({ pic: sprites.icon(device.kind), what: device.name || say('device.nameless'), press: () => this.page.showDevice(device),
                      about: [seat && seat.ip, happened].filter(Boolean).join(' · ') });
  }

  // --- findings ---------------------------------------------------------------------------------
  /** What a shelf holds: a sign, a name, how many, and what a click tells. */
  entries(shelf) {
    const kinds = new Map();
    for (const finding of this.page.world.findings) kinds.set(finding.kind, [...(kinds.get(finding.kind) || []), finding]);
    const order = [...new Set([...Object.keys(Journal.KINDS), ...kinds.keys()])];
    const found = order.filter((kind) => kinds.has(kind) && Journal.kind(kind).shelf === shelf).map((kind) => {
      const { icon, unit } = Journal.kind(kind);
      const list = kinds.get(kind);
      const many = unit === 'rule' ? list.reduce((sum, one) => sum + one.rules.length, 0) : list.length;
      return { icon, title: say(`find.short.${kind}`), how: Count.of(many, unit), press: () => this.page.book.tell('finding', kind) };
    });
    return shelf === 'info' ? [...found, ...this.service()] : found;
  }

  /** One kind of findings in full. With none of them left there is nothing to tell: the router has been mended. */
  tellFinding(kind) {
    const found = this.page.world.findings.filter((one) => one.kind === kind);
    if (!found.length) return false;
    this.page.details.finding(kind, found);
    return true;
  }

  /** What the map could not read or set aside, in its own words. */
  notes() {
    const { world } = this.page;
    return [...world.notes, world.traffic && world.traffic.missing].filter(Boolean);
  }

  tellNotes() {
    const notes = this.notes();
    if (!notes.length) return false;
    this.page.details.notes(notes);
    return true;
  }

  /** The map's own notes, and the one thing it can be told: who sees it. The latter only where it may be told so. */
  service() {
    const { settings, book } = this.page;
    const notes = this.notes();
    const networks = this.page.watched();
    return [
      notes.length && { icon: 'notes', title: say('notes.title'), how: String(notes.length), press: () => book.tell('notes') },
      settings && { icon: 'eye', title: say('watchers.title'), press: () => book.tell('watchers'),
                    how: say('watchers.some', { shown: networks.filter(({ sees }) => sees).length, all: networks.length }) },
    ].filter(Boolean);
  }

  rows(shelf) {
    const entries = this.entries(shelf);
    if (!entries.length) return [Rows.words(say('journal.clean'), 'quiet')];
    return entries.map(({ icon, title, how, press }) => Rows.row({ pic: Icon.of(icon), what: title, how, press }));
  }
}
