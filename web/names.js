'use strict';

/*
 * The page of names: the router's own static DNS records, and where each of them leads.
 *
 * Every device that asks the router for names gets these answers, so this is the list of names that mean something at home.
 * Nothing here is typed: every notice is a record as the router holds it. Whoever answers to names — the router, a device,
 * somebody outside — has a board, and the names are pinned to it; those that lead to nobody hang on boards of their own, above
 * the rest. Below them: whom each network's devices ask. Where that is not the router, the names above do not work there.
 *
 * The page holds no words of its own: every line comes from the dictionary in lang.js, by key.
 */

class NamesPage extends Scene {
  async ask() {
    return Api.request('GET', `/api/names?lang=${tongue.code}`);
  }

  nodes(face) {
    return new NameBoards(this).nodes(face);
  }
}

/** The boards, as one answer of the server fills them. */
class NameBoards {
  //: So many letters fit a notice in two lines; a longer note gets the width of two notices.
  static SHORT = 46;

  constructor({ answer, world, sprites }) {
    Object.assign(this, { answer, world, sprites });
    //: The names DSM opens a service by. Only these notices lead anywhere: behind the rest there may be no page at all.
    this.served = new Set(world.gate.doors.map((door) => door.name));
    //: What nearly every name ends with: said once at the top, and left off the notices.
    this.tail = Scene.usual(answer.places.flatMap((place) => place.names.map((record) => record.name.replace(/^[^.]+/, ''))));
  }

  nodes(face) {
    const { places } = this.answer;
    const [lost, held] = [places.filter((place) => place.where === 'nobody'), places.filter((place) => place.where !== 'nobody')];
    const [many, single] = [held.filter((place) => place.names.length > 1), held.filter((place) => place.names.length === 1)];
    const sides = [many.map((place) => this.board(place)), single.length ? [this.singles(single)] : []].filter((side) => side.length);
    return [
      Rows.speaker(face, this.lead()),
      lost.length ? this.lost(lost) : '',
      sides.length ? Rows.node('div', sides.length > 1 ? 'boards' : 'boards whole', ...sides.map((side) => Rows.node('div', 'side', ...side))) : '',
      this.askers(),
    ];
  }

  /** How many names there are and what the short ones end with; or why there are none: nothing was read, or the router holds none. */
  lead() {
    const names = this.answer.places.reduce((sum, place) => sum + place.names.length, 0);
    if (!names) return this.answer.missing || say('names.none');
    return [say('names.lead', { names: Count.of(names, 'name') }), this.tail && say('names.tail', { tail: this.tail })].filter(Boolean).join(' ');
  }

  // --- a board ------------------------------------------------------------------------------------
  board(place) {
    const usual = { ttl: Scene.usual(place.names.map((record) => record.ttl)), note: Scene.usual(place.names.map(NameBoards.pattern)) };
    const same = [usual.ttl && say('names.ttl', { ttl: usual.ttl }), usual.note].filter(Boolean).join(' · ');
    return Rows.node('section', 'board',
      Rows.node('header', 'plate', this.face(place), Rows.node('h2', '', NameBoards.holder(place)), this.home(place)),
      Rows.node('div', 'notices', ...place.names.map((record) => this.notice(record, usual))),
      same && Rows.words(say('names.mostly', { same }), 'same'));
  }

  /** Whoever answers to one name only shares a board with the others like that: each has a notice, and is named on it. */
  singles(places) {
    return Rows.node('section', 'board', Rows.node('header', 'plate', Rows.node('h2', '', say('names.singles'))),
      Rows.node('div', 'notices held', ...places.map((place) => {
        const notice = this.notice(place.names[0], {});
        notice.append(Rows.node('span', 'whose', this.face(place), Rows.node('span', '', NameBoards.holder(place)), this.home(place)));
        return notice;
      })));
  }

  /** The names that lead to nobody, and why that may be: a device switched off, or one that is gone and left its name behind. */
  lost(places) {
    return Rows.node('section', 'boards lost', Rows.node('div', '', Rows.node('h2', 'bad', say('names.lost')), Rows.words(say('names.lost.hint'), 'quiet')),
      ...places.map((place) => this.board(place)));
  }

  /**
   * Who holds an answer, by the kind the server found. A kind this page does not know is
   * shown as it came rather than dressed up as one it does.
   */
  static holder(place) {
    const holders = {
      router: () => say('names.router'),
      device: () => place.who || say('names.unnamed'),
      nobody: () => say('names.nobody'),
      beyond: () => say('names.beyond', { type: place.names[0].type }),
    };
    return (holders[place.where] || (() => place.where))();
  }

  /** A device has its picture from the map, the router his own; an answer outside is an arrow out, and nobody is a mark to look into. */
  face(place) {
    const faces = {
      router: () => this.sprites.icon('router'),
      device: () => this.sprites.icon((this.world.dweller(place.to) || { kind: '' }).kind),
      beyond: () => Icon.of('away'),
    };
    return (faces[place.where] || (() => Icon.of('heed')))();
  }

  /** The answer itself, and the network it stands in, by its flag. An address in none of them says so. */
  home(place) {
    if (place.where === 'beyond') return Rows.node('span', 'yard', place.to);
    return Rows.node('span', 'yard', Icon.pennant(this.world.colour(place.to)), `${place.to} · ${place.segment || say('names.outside')}`);
  }

  // --- a notice -----------------------------------------------------------------------------------
  /**
   * One name, and what else the router says of it: whatever is unusual, then its note. What most of the board has is said under
   * it, so a record that lacks it says that it does.
   */
  notice(record, usual) {
    const own = (value, common, told, none) => (value === common ? '' : (value ? told() : common && say(none)));
    const about = [record.type !== 'A' && record.type, record.pattern && say('names.pattern'), record.subdomains && say('names.subdomains'),
                   record.disabled && say('names.disabled'), this.tail && !record.name.includes('.') && say('names.whole'),
                   own(record.ttl, usual.ttl, () => say('names.ttl', { ttl: record.ttl }), 'names.no-ttl'),
                   own(NameBoards.pattern(record), usual.note, () => record.comment.replace(`${record.name} -> `, '→ '), 'names.no-note'),
    ].filter(Boolean).join(' · ');
    const leads = this.served.has(record.name) && !record.disabled;
    const notice = Rows.node(leads ? 'a' : 'div', record.disabled ? 'notice off' : 'notice', Rows.node('b', '', this.short(record.name)),
                             about && Rows.node('small', '', about));
    if (about.length > NameBoards.SHORT) notice.classList.add('wide');
    notice.title = [record.name, record.comment].filter(Boolean).join('\n');
    if (leads) notice.setAttribute('href', `https://${record.name}/`);
    return notice;
  }

  /** A name without the tail they all have. */
  short(name) {
    return this.tail && name.endsWith(this.tail) && name.length > this.tail.length ? name.slice(0, -this.tail.length) : name;
  }

  /** A note without the name in it: with most of them it is then one and the same, word for word. */
  static pattern(record) {
    return record.comment.split(record.name).join('…');
  }

  // --- who asks ----------------------------------------------------------------------------------
  /** Whose devices ask the router for names, by what their DHCP hands out. A network that is told to ask elsewhere stands apart. */
  askers() {
    const { askers } = this.answer;
    if (!askers.length) return '';
    const [ours, others] = [askers.filter((one) => one.router), askers.filter((one) => !one.router)];
    const title = others.length ? (ours.length ? 'names.ask.some' : 'names.ask.none') : 'names.ask.all';
    return Rows.node('section', 'askers', Rows.node('b', '', say(title)), ...ours.map((one) => this.asker(one)),
      ...others.map((one) => Rows.node('span', 'bad', this.asker(one), ` ${NameBoards.told(one)}`)));
  }

  asker(one) {
    const asker = Rows.node('span', 'yard', Icon.pennant(this.world.colour(one.network)), one.segment || one.network);
    asker.title = `${one.network} · ${NameBoards.told(one)}`;
    return asker;
  }

  /** Which DNS server a network's DHCP hands out, if any. */
  static told({ router, servers }) {
    if (router === null) return say('names.asker.unset');
    return say(router ? 'names.asker.router' : 'names.asker.elsewhere', { servers: servers.join(', ') });
  }
}

Tongue.start().then(() => new NamesPage().start());
