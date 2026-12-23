'use strict';

/*
 * The details of what was chosen on the map: a device, a network, a road, the router, a finding. A portrait, a name, and under
 * it what there is to tell, in short rows; the rest opens by a click.
 *
 * What is asked and reckoned is the map page's business; here is only how it is told.
 */

class Details {
  constructor(page, node) {
    this.page = page;
    this.node = node;
    this.turned = false;
  }

  /**
   * What a leaf holds, see Rows.leaf(). Its cross drops the choice, as a click on the grass does. The same one told anew stays as
   * the reader has it, see Reading. A new one has nothing open on it yet and is read from its beginning; it takes the place of the
   * old one at once, for on a phone an empty leaf, if only for a moment, lets the whole page slip down.
   */
  show(leaf) {
    const nodes = Rows.leaf({ ...leaf, close: () => this.page.forget() });
    if (!this.turned) {
      Reading.through(this.node, nodes);
      return;
    }
    this.turned = false;
    this.node.replaceChildren(...nodes);
    this.node.scrollTop = 0;
  }

  /** What is told next is another thing. */
  turn() {
    this.turned = true;
  }

  /** The name of what lies open; empty while the next thing has not been told yet. */
  title() {
    return this.turned ? '' : this.node.querySelector('h2').textContent;
  }

  /** Nothing is chosen. */
  wait() {
    this.node.replaceChildren(Rows.words(say('details.hint'), 'quiet'));
  }

  // --- what is said of a device wherever it is named --------------------------------------------
  /** The address a device answers at: the one it holds now, or the last it held. None when the map knows of no address. */
  static seat(device) {
    return device.seats.find((one) => one.online) || device.seats[0] || null;
  }

  /**
   * The router's "3h20m", said plainly. "never" does not mean "never switched on" but "we have not seen it at this address":
   * the lease may be minutes old and have met nobody yet.
   */
  static ago(last) {
    if (!last) return '';
    if (last === 'never') return say('ago.never');
    const parts = [...String(last).matchAll(/(\d+)([wdhms])/g)].map(([, number, unit]) => say(`span.unit.${unit}`, { number }));
    return parts.length ? say('ago.seen', { span: parts.slice(0, 2).join(' ') }) : '';
  }

  /** A dweller's line: name, address, and when it was last seen if it is not online. */
  static dweller(device) {
    const seat = Details.seat(device) || {};
    const ago = device.online ? '' : Details.ago(seat.last);
    return `${device.name || say('device.nameless')} · ${seat.ip}${ago ? ` — ${ago}` : ''}${device.hidden ? say('device.hidden') : ''}`;
  }

  colour(key) {
    return (this.page.world.network(key) || { colour: Look.STONE }).colour;
  }

  // --- a device ---------------------------------------------------------------------------------
  /** `reach` is where it may go, line by line; null when the map cannot say: a device of a network that is not ours. */
  device(device, reach) {
    const { page } = this;
    const beyond = page.beyondOnly(device);
    const seat = Details.seat(device);
    const walks = new Walks(page, device).rows();
    this.show({
      face: Portrait.framed(page.sprites.icon(device.kind, 5), this.colour(seat && seat.segment)),
      title: device.name || say('device.nameless'),
      under: device.seats.map((one) => this.seat(one)),
      tools: seat ? [Rows.button(say('details.copy-ip'), () => page.copy(seat.ip))] : [],
      parts: [
        beyond ? Rows.words(say('outpost.not-ours'), 'quiet') : '',
        reach ? Rows.part(say('device.reach'), ...Reach.rows(reach, page)) : '',
        walks.length || device.online ? Rows.part(say('device.walks-now'), ...(walks.length ? walks : [Rows.words(say('device.walks-nowhere'), 'quiet')])) : '',
        beyond || !seat ? '' : Rows.part(say('doors.title'), Rows.node('div', 'doors', ...this.knocked(device))),
        this.hardware(device),
        Rows.fold('edit', say('details.edit'), '', page.naming(device), page.kinds(device), page.tools(device)),
      ],
    });
  }

  /** An address and where it is; in a quieter hand, whether it is online, when it was last seen and how the router came to know it. */
  seat(seat) {
    const { page } = this;
    const told = [say(seat.online ? 'device.online' : 'device.offline'), Details.ago(seat.last), seat.seen.map((one) => say(`seen.${one}`)).join(', ')];
    return Rows.node('p', 'seat', Icon.lamp(seat.online ? 'good' : 'off'), Rows.node('b', '', seat.ip),
                     Rows.node('span', 'yard', page.sign(seat.segment), page.titleOf(seat.segment)),
                     // The dot stays at the end of its line: a line is not begun with one.
                     Rows.node('small', '', told.filter(Boolean).join('\u00a0· ')));
  }

  /** The knock's answer comes after the rest of the leaf, and only this part of it is told anew. */
  doors(device) {
    const box = this.node.querySelector('.doors');
    if (box) box.replaceChildren(...this.knocked(device));
  }

  /** What is known of the doors: what each one that opened is, what lives behind it and its number; or why nothing is. */
  knocked(device) {
    const { page } = this;
    if (page.world.past) return [Rows.words(say('doors.then'), 'quiet')];
    const known = page.doors.get(MapPage.door(device));
    if (known.waits) return [Rows.words(say('doors.knocking'), 'quiet')];
    const again = Rows.button(say('doors.knock-again'), () => page.knock(device, true));
    if (known.error) return [Rows.words(say('doors.failed', { why: known.error }), 'quiet'), again];
    const rows = known.open.map((door) => Rows.row({ pic: Icon.of('door'), what: say(door.name), about: say(door.about), how: String(door.port) }));
    const from = say('doors.knocked', { from: known.from || say('doors.from-unknown'), knocked: known.knocked, took: known.took });
    const far = !rows.length && Details.elsewhere(known.from, known.ip);
    return [...(rows.length ? rows : [Rows.words(say('doors.none'))]), Rows.words(from, 'quiet'),
            far && Rows.words(say('doors.from-elsewhere'), 'quiet'), again].filter(Boolean);
  }

  /** We knocked from another network: that must be said, or an empty answer would lie. */
  static elsewhere(from, ip) {
    const net = (address) => String(address).split('.').slice(0, 3).join('.');
    return Boolean(from) && net(from) !== net(ip);
  }

  //: Of a whole card the map tells what a machine is asked about most; the rest is on the page of hardware.
  static HARDWARE = [
    { icon: 'chip', told: ({ cpu, cores }) => [cpu, cores && Count.of(Number(cores), 'core')].filter(Boolean).join(' · ') },
    { icon: 'memory', told: ({ ram_gb: size, ram_type: type }) => [size && `${size} ${say('specs.unit.gb')}`, type].filter(Boolean).join(' ') },
    { icon: 'disk', told: ({ disks }) => (disks || []).join('\n') },
  ];

  /** A card that could not be read (null) and a card nobody wrote are told apart. */
  hardware(device) {
    const cells = Object.fromEntries((device.specs || []).map((row) => [row.key, row.value]));
    const rows = Details.HARDWARE.map(({ icon, told }) => ({ icon, what: told(cells) })).filter(({ what }) => what)
      .map(({ icon, what }) => Rows.row({ pic: Icon.of(icon), what, name: 'thing' }));
    const filled = device.specs && device.specs.length;
    const all = Rows.node('a', 'button', say(filled ? 'details.specs.all' : 'details.specs.fill'));
    all.setAttribute('href', `/specs.html?device=${encodeURIComponent(device.key)}`);
    if (!filled) rows.push(Rows.words(say(device.specs === null ? 'device.specs.unread' : 'device.specs.none'), 'quiet'));
    return Rows.part(say('device.specs'), ...rows, all);
  }

  // --- a network --------------------------------------------------------------------------------
  /**
   * `folk` are all its devices, `notes` what DSM on the NAS changes for it, `reach` where its devices may go. The network beyond
   * the gate is told as what it is: our address there, who is in charge, and that its rules are not ours.
   */
  castle(segment, folk, notes, reach) {
    const post = this.page.world.outpost || {};
    const facts = segment.outside
      ? [say('outpost.ours', { ours: segment.gateway }), post.gate ? say('outpost.gate', { gate: post.gate }) : say('outpost.no-gate')]
      : [say('castle.gateway', { gateway: segment.gateway }), say(segment.temporary ? 'castle.temporary' : 'castle.permanent')];
    // Worth a line only when the castle's name was given on the map: one that already is the interface's says nothing twice.
    if (segment.title !== segment.key) facts.push(say('castle.on-router', { key: segment.key }));
    const [here, gone] = [true, false].map((online) => folk.filter((device) => device.online === online));
    this.show({
      face: Portrait.castle(segment.colour), title: segment.title,
      under: [Rows.words([segment.network, segment.vlan && `VLAN ${segment.vlan}`].filter(Boolean).join(' · ')),
              ...facts.map((fact) => Rows.words(fact, 'quiet'))],
      parts: [
        folk.length ? '' : Rows.words(say('castle.nobody'), 'quiet'),
        here.length ? Rows.part(say('castle.here', { count: here.length }), this.folk(here)) : '',
        gone.length ? Rows.fold('gone', say('castle.gone', { count: gone.length }), '', this.folk(gone)) : '',
        segment.outside ? Rows.words(say('outpost.not-ours'), 'quiet') : '',
        reach.length ? Rows.part(say('device.reach'), ...Reach.rows(reach, this.page)) : '',
        Details.gate(notes),
      ],
    });
  }

  /** What DSM on the NAS changes, under its own heading; nothing at all when it changes nothing. */
  static gate(notes) {
    return notes.length ? Rows.fold('gate', say('gate.notes'), notes.length, Rows.list(notes)) : '';
  }

  folk(devices) {
    return Rows.node('div', 'folk', ...devices.map((device) => Rows.row({
      pic: this.page.sprites.icon(device.kind), what: device.name || say('device.nameless'), about: (Details.seat(device) || { ip: '' }).ip,
      hint: Details.dweller(device), press: () => this.page.showDevice(device), name: device.online ? '' : 'off' })));
  }

  // --- a road and the router --------------------------------------------------------------------
  static TONES = { all: 'good', most: 'good', ports: 'half', shut: 'bad', puzzle: 'half' };

  /** One way of a road; `key` is the end it is told by. */
  way(road, key) {
    const about = [
      road.only && say('road.only', { name: road.only }), road.shutTo && say('road.except', { where: road.shutTo }),
      // Of a road that is open but for its exceptions the signs say "any", which it is anyway.
      road.width === 'ports' && road.signs.join(', '), road.byDefault && say('road.no-rule'), road.dead && say('road.never-used'),
      road.renamed.length && say('road.renamed'),
    ].filter(Boolean).join(' · ');
    return Rows.row({ pic: road.dead ? Icon.of('moss') : this.page.sign(key), what: this.page.titleOf(key), about,
                      how: say(`road.short.${road.width}`), tone: Details.TONES[road.width] });
  }

  roads(corridor, notes) {
    const ways = (way) => corridor.ways.filter((one) => one.way === way).map(({ road }) => this.way(road, way === 'out' ? road.target : road.source));
    const [out, back] = [ways('out'), ways('in')];
    const rules = new Map(corridor.ways.flatMap((way) => way.road.openings.flatMap((opening) => opening.rules)).map((rule) => [rule.id || rule.index, rule]));
    this.show({
      face: Portrait.road(corridor.ways.every((way) => way.road.dead)), title: say('road.of', { title: corridor.title }),
      parts: [
        out.length ? Rows.part(say('road.out'), ...out) : '',
        back.length ? Rows.part(say('road.in'), ...back) : '',
        Details.gate(notes),
        rules.size ? Rows.fold('rules', say('road.opened-by'), rules.size, ...[...rules.values()].map((rule) => this.rule(rule))) : '',
      ],
    });
  }

  /** What shuts a road, rule by rule under each road that is shut. `title` is whose roads they are. */
  shut(title, roads) {
    const name = (key) => this.page.titleOf(key);
    this.show({
      face: Portrait.road(true), title: say('shut.head'),
      parts: roads.length
        ? roads.map((road) => Rows.part(`${name(road.source)} → ${name(road.target)}`, ...road.shutBy.map((rule) => this.rule(rule))))
        : [Rows.words(say('shut.nobody', { title }), 'quiet')],
    });
  }

  /** A rule: its caption, its number and how often it fired. */
  rule(rule) {
    return Rows.row({ what: Details.caption(rule), about: Details.fired(rule), name: 'rule' });
  }

  /** A rule worth a look. That it never fired is not said twice. */
  culprit(kind, rule) {
    const about = kind === 'dead-rule' ? say('rule.number', { index: rule.index }) : Details.fired(rule);
    return Rows.row({ what: Details.caption(rule), about, name: 'rule', ...this.mending([rule]) });
  }

  static caption(rule) {
    return rule.comment || say('change.uncaptioned');
  }

  static fired(rule) {
    return say('rule.fired', { index: rule.index, count: Count.of(rule.packets, 'packet') });
  }

  /**
   * What a row has for whoever would mend the rules: a button that copies the lines for the router, and under the row the lines
   * themselves, to be read before they are run. They are handed over, never run: the map changes nothing in the network. Rules
   * with no lines have neither.
   */
  mending(rules) {
    const commands = rules.map((rule) => rule.command).filter(Boolean);
    if (!commands.length) return {};
    const many = commands.length > 1;
    const button = Rows.button(many ? `⧉ ${commands.length}` : '⧉', () => this.page.copy(commands.join('\n')), 'mini');
    button.title = many ? say('copy.lines', { lines: Count.of(commands.length, 'line') }) : say('menu.copy-command');
    return { how: button, key: `rule ${rules.map((rule) => rule.id || rule.index).join()}`, more: Rows.node('pre', 'command', commands.join('\n')) };
  }

  router() {
    const { roads, ends } = this.page.world;
    this.show({ face: Portrait.guardian(), title: say('town.head'),
                parts: [Rows.part('', ...roads.filter((road) => road.target === ends.router).map((road) => this.way(road, road.source)))] });
  }

  // --- what the journal leads to ---------------------------------------------------------------
  finding(kind, found) {
    const { icon, unit, shelf } = Journal.kind(kind);
    const rules = found.flatMap((one) => one.rules);
    const rows = unit === 'rule' ? rules.map((rule) => this.culprit(kind, rule)) : this.paths(kind, found);
    // The rules a router comes with guard it, and it is easier to remove one than to know what it was for.
    const factory = shelf === 'check' && rules.some((rule) => /^defconf\b/.test(rule.comment || ''));
    this.show({
      face: Portrait.sign(icon), title: say(`find.short.${kind}`), under: [Rows.words(say(`find.why.${kind}`))],
      parts: [Rows.part('', ...rows), factory ? Rows.words(say('findings.defconf'), 'quiet') : ''],
    });
  }

  /**
   * Roads gathered under the rules that opened them: it is a rule that one mends. Roads of one rule that lead to one place make one
   * line — "Home, Office → internet". A finding that names no road is told in the server's own words.
   */
  paths(kind, found) {
    const heaps = new Map();
    for (const finding of found) {
      const key = finding.rules.map((rule) => rule.id || rule.index).join();
      heaps.set(key, [...(heaps.get(key) || []), finding]);
    }
    return [...heaps.values()].map((list) => {
      const { rules } = list[0];
      const lines = [...rules.map(Details.fired), ...Details.together(list, (key) => this.page.titleOf(key))];
      return Rows.row({ what: rules.length ? rules.map(Details.caption).join(', ') : say('road.by-default'), name: 'rule',
                        about: lines.map((line) => Rows.node('span', 'path', line)), ...(Journal.kind(kind).shelf === 'check' ? this.mending(rules) : {}) });
    });
  }

  static together(found, name) {
    const to = (map, key, one) => map.set(key, [...(map.get(key) || []), one]);
    const [from, ends] = [new Map(), new Map()];
    for (const { road } of found) if (road) to(from, road.source, name(road.target));
    for (const [source, targets] of from) to(ends, targets.join(', '), name(source));
    return [...[...ends].map(([targets, sources]) => `${sources.join(', ')} → ${targets}`), ...found.filter(({ road }) => !road).map(({ text }) => text)];
  }

  notes(said) {
    this.show({ face: Portrait.sign('notes'), title: say('notes.title'), under: [Rows.words(say('notes.why'))], parts: [Rows.part('', Rows.list(said))] });
  }

  /**
   * Who sees the map, tick by tick. It is a setting of the map, not of the network: the router is untouched. One's own network
   * cannot be unticked — nobody would be left to tick it back — and it is the server that says so.
   */
  watchers() {
    const ticks = this.page.watched().map(({ segment, sees }) => {
      const tick = document.createElement('input');
      Object.assign(tick, { type: 'checkbox', name: segment.network, value: segment.network, defaultChecked: sees });
      return { tick, node: Rows.node('label', '', tick, Rows.node('span', '', segment.title), Rows.node('small', 'quiet', segment.network)) };
    });
    const save = Rows.button(say('save'), () => this.page.showTo(ticks.filter(({ tick }) => tick.checked).map(({ tick }) => tick.value)));
    this.show({ face: Portrait.sign('eye'), title: say('watchers.title'), parts: [Rows.node('div', 'watchers', ...ticks.map(({ node }) => node), save)] });
  }

  found(devices) {
    this.show({ face: Portrait.sign('seek'), title: say('seek.found', { count: devices.length }),
                parts: [devices.length ? Rows.part('', this.folk(devices)) : Rows.words(say('seek.nobody'), 'quiet')] });
  }
}
