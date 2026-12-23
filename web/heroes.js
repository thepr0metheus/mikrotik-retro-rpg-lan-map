'use strict';

/*
 * The machines as a game shows its heroes: a portrait, a name and three lines of strength. The rest of a card opens by a click.
 */

class Heroes {
  //: What it is, by the system on it: a device's picture is what its owner picked, and a server may well have a switch for one.
  static HAND = /^(iOS|iPadOS|Android)/;
  static GROUPS = ['big', 'hand'];

  constructor(page) {
    const { devices, fields } = page.answer;
    this.page = page;
    this.filled = devices.filter((one) => one.specs);
    this.empty = devices.filter((one) => !one.specs);
    this.disk = fields.find((field) => field.key === 'disks').row;
  }

  nodes(face, tools) {
    const { devices, missing } = this.page.answer;
    const told = this.filled.length ? say('specs.lead', { filled: this.filled.length, all: devices.length }) : say('specs.none');
    const lead = [missing, told].filter(Boolean).join(' ');
    return [
      Rows.node('div', 'lead', Rows.speaker(face, lead), ...tools),
      ...Heroes.GROUPS.map((group) => {
        const some = Heroes.twins(this.filled.filter((one) => Heroes.group(one) === group).sort(Heroes.order));
        return some.length ? Heroes.shelf(group, some.length, Rows.node('div', 'heroes', ...some.map((twins) => this.hero(twins)))) : '';
      }),
      this.empty.length ? Heroes.shelf('none', this.empty.length, Rows.node('div', 'chips', ...this.empty.sort(Heroes.order).map((one) => this.chip(one)))) : '',
    ];
  }

  static shelf(group, count, ...inside) {
    return Rows.node('section', 'shelf-of', Rows.heading(say(`specs.group.${group}`), count), ...inside);
  }

  static group(entry) {
    return Heroes.HAND.test(entry.specs.os || '') ? 'hand' : 'big';
  }

  /** Those on the network first, and by name. */
  static order(one, other) {
    return Number(other.online) - Number(one.online) || one.name.localeCompare(other.name);
  }

  /** A machine written down twice is still one hero, with both its addresses. */
  static twins(entries) {
    const heaps = new Map();
    for (const entry of entries) heaps.set(Card.same(entry), [...(heaps.get(Card.same(entry)) || []), entry]);
    return [...heaps.values()];
  }

  hero(twins) {
    const [entry] = twins;
    const homes = twins.map((one) => Rows.node('small', '', Card.lamp(one), Card.where(one)));
    const hero = Rows.button('', () => this.page.choose(entry.device), 'hero');
    hero.title = entry.specs.model || '';
    hero.append(this.page.portrait(entry), Rows.node('span', 'who', Rows.node('b', '', Card.name(entry)), Rows.node('span', 'homes', ...homes),
      ...this.force(entry.specs).map(({ icon, text }) => Rows.node('span', 'force', Icon.of(icon, 1.5), text))));
    return hero;
  }

  /** A device nobody has written a card for yet. */
  chip(entry) {
    const chip = Rows.button('', () => this.page.choose(entry.device), 'chip');
    chip.title = Card.where(entry);
    chip.append(this.page.sprites.icon(entry.kind), Card.name(entry));
    return chip;
  }

  // --- strength -----------------------------------------------------------------------------------
  /** The processor, the memory, the disks. A line nobody wrote is not there at all: it is no "0". */
  force({ cpu, cores, ram_gb: size, ram_type: type, disks }) {
    return [
      // After a colon stands what its cores are, which is for the whole card.
      { icon: 'chip', text: [cpu && cpu.split(':')[0], cores && Count.of(cores, 'core')].filter(Boolean).join(' · ') },
      { icon: 'memory', text: [size && Amount.told(size, this.disk.units), type].filter(Boolean).join(' ') },
      { icon: 'disk', text: this.disks(disks || []) },
    ].filter(({ text }) => text);
  }

  /** "2 × 8 TB", "1 TB + 931 GB": the sizes and not their sum, which for disks that mirror one another would be a lie. */
  disks(disks) {
    const many = new Map();
    for (const disk of disks) many.set(disk[this.disk.number], (many.get(disk[this.disk.number]) || 0) + 1);
    return [...many].map(([size, count]) => `${count > 1 ? `${count}\u00a0×\u00a0` : ''}${Amount.told(size, this.disk.units)}`).join(' + ');
  }
}
