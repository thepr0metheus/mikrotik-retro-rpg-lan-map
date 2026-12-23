'use strict';

/*
 * The page of services and networks: who the network is talking to out in the world, and who of the house goes there.
 *
 * Nothing here is typed. Every arrow is a far end of the live walks in the latest snapshot, named by the router's own answers —
 * now, or remembered — or by the map's table of houses, and whatever none of them could name is listed as nameless rather than
 * passed over: by those who go there, for it is them one would ask.
 *
 * The page holds no words of its own: every line comes from the dictionary in lang.js, by key.
 */

class HousesPage extends Scene {
  async ask() {
    return Api.request('GET', `/api/houses?lang=${tongue.code}`);
  }

  nodes(face) {
    return new Guidepost(this).nodes(face);
  }
}

/** The post with its arrows, as one answer of the server puts them up. */
class Guidepost {
  constructor({ answer, world, sprites }) {
    Object.assign(this, { answer, world, sprites });
  }

  nodes(face) {
    const { known, unknown } = this.answer;
    const post = known.length ? Rows.node('ul', 'post', ...known.map((one) => this.arrow(one))) : '';
    const strangers = unknown.length ? this.strangers() : '';
    return [
      Rows.speaker(face, this.lead()),
      post || strangers ? Rows.node('div', post && strangers ? 'journeys' : 'journeys whole', post, strangers) : '',
    ];
  }

  /** With nobody known there may still be somebody out there, or nobody at all, or nothing was looked at: three different answers. */
  lead() {
    const { known, unknown, missing } = this.answer;
    if (known.length) return say('houses.lead', { services: Count.of(known.length, 'with'), first: known[0].who });
    if (unknown.length) return say('houses.all-nameless');
    return missing || say('houses.none');
  }

  /** The longer the more connections: the share of the busiest. How many pixels that is, the style sheet knows: a phone is narrower. */
  arrow(one) {
    const sign = Rows.node('div', 'arrow', Rows.node('span', '', one.who), Rows.node('b', '', one.count.toLocaleString(tongue.code)));
    sign.style.setProperty('--share', (one.count / this.answer.known[0].count).toFixed(3));
    return Rows.node('li', '', sign, Rows.node('div', 'beside', this.visitors(one),
      one.addresses > 1 ? Rows.node('small', '', Count.of(one.addresses, 'address')) : '', one.by === 'name' ? '' : Guidepost.guess(one.by)));
  }

  /** A name that is not the router's answer of now is a guess, the surer or the less so, and says which. */
  static guess(by) {
    const guess = Rows.node('small', '', say(`houses.by.${by}`));
    guess.title = say(`houses.by.${by}.why`);
    return guess;
  }

  // --- who goes there ----------------------------------------------------------------------------
  visitors(one) {
    return Rows.node('div', 'visitors', ...this.who(one).map((visitor) => Rows.node('span', 'visitor', this.sprites.icon(visitor.kind), visitor.name,
      Rows.node('b', '', visitor.count.toLocaleString(tongue.code)))));
  }

  /** Who goes to a far end, the busiest first. A device with two addresses, at home and over the VPN, is still one. */
  who({ visitors }) {
    const many = new Map();
    for (const { ip, count } of visitors) {
      const device = this.world.dweller(ip) || { key: ip, name: '', kind: '' };
      const kept = many.get(device.key) || { key: device.key, name: device.name || ip, kind: device.kind, count: 0 };
      kept.count += count;
      many.set(device.key, kept);
    }
    return [...many.values()].sort((one, other) => other.count - one.count);
  }

  /** The addresses nothing could name, by who goes there. */
  strangers() {
    const heaps = new Map();
    for (const { ip, visitors } of this.answer.unknown) {
      for (const visitor of this.who({ visitors })) {
        const heap = heaps.get(visitor.key) || { ...visitor, ends: [] };
        heap.ends.push(visitor.count > 1 ? `${ip} ×${visitor.count}` : ip);
        heaps.set(visitor.key, heap);
      }
    }
    const rows = [...heaps.values()].sort((one, other) => other.ends.length - one.ends.length)
      .map(({ name, kind, ends }) => Rows.row({ pic: this.sprites.icon(kind), what: name, about: ends.map((end) => Rows.node('span', 'path', end)),
                                                how: String(ends.length), name: 'rule' }));
    return Rows.node('section', 'panel', Rows.heading(say('houses.nameless'), this.answer.unknown.length), Rows.words(say('houses.nameless.why'), 'quiet'), ...rows);
  }
}

Tongue.start().then(() => new HousesPage().start());
