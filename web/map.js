'use strict';

/*
 * The map page: castles, one road each, and the houses that are home right now.
 *
 * The page draws and decides nothing. Widths, ports and findings come from /api/map; the only
 * thing it ever sends back is where a thing was dragged (one fact, one place).
 *
 * Nor does it hold any words of its own: every line a reader sees comes from the dictionary
 * in lang.js, by key. What arrives from the server is already said in the chosen language,
 * bar a handful of codes the page has to draw differently — a road's width, a finding's kind,
 * a device's kind. Those it says out of the same dictionary.
 */

class Places {
  /** Where things stand. What nobody moved is laid out to plan: castles in the corners. */
  constructor(saved, keys) {
    this.places = { ...saved };
    this.keys = keys;
    //: The points that things standing beside something are kept by: see beside().
    this.anchors = {};
    //: Where things nobody has moved stand, when their places by plan are taken: see settle().
    this.settled = {};
  }

  static SPOTS = [[-1, -1], [1, -1], [-1, 1], [1, 1], [-1, 0], [1, 0]];
  static STEP = { x: 330, y: 240 };
  //: Where a thing that stands beside something goes while nobody has moved it: its offset
  //: from that point. Every one of them is a stand, and what is kept is a corner beside it, not
  //: its foot: see Stand.AT. The stand of names is just off the router square's lower right
  //: corner, the one of hardware just off its upper right one — the other corners are where
  //: Docker's stand and the stand of DSM's gate go when the map cannot tell its own house; the
  //: stand of services on the beach left of the pier, clear of the road that comes down to it,
  //: and the book and the robot right of that road. The point of DSM's gate is already the
  //: spot its stand is on: see gateCorner().
  static BESIDE = { notices: { x: 6, y: 6 }, forge: { x: 6, y: -82 }, signpost: { x: -112, y: -120 },
                    docker: { x: -86, y: 6 }, story: { x: 36, y: -106 }, guide: { x: 108, y: -128 },
                    gate: { x: 0, y: 0 } };

  /**
   * Keeps a thing beside a point that moves: its place is saved as an offset from the point,
   * so it goes wherever the point goes. The stand of names is by the corner of the router's
   * square, which moves with the router and grows with the roads that come into it.
   */
  beside(name, point) {
    this.anchors[name] = point;
  }

  of(name) {
    const saved = this.places[name];
    if (!saved) return this.settled[name] || this.byDefault(name);
    const point = this.anchors[name] || { x: 0, y: 0 };
    return { x: point.x + saved[0], y: point.y + saved[1] };
  }

  /**
   * Finds everyone among `names` a place of their own in the room there is. What a human has moved stays where they put
   * it — there they knew what they wanted — and takes its room first; the rest go to the free place nearest to the one
   * they have by plan. `boxOf(name, at)` is the ground a thing takes when it stands at a place.
   */
  settle(names, room, boxOf) {
    for (const name of names) if (this.places[name]) room.taken.push(boxOf(name, this.of(name)));
    for (const name of names) {
      if (this.places[name]) continue;
      const at = this.byDefault(name);
      const box = boxOf(name, at);
      const spot = room.settle(box);
      this.settled[name] = { x: at.x + spot.x - box.x, y: at.y + spot.y - box.y };
    }
  }

  byDefault(name) {
    const point = this.anchors[name];
    if (point) return { x: point.x + Places.BESIDE[name].x, y: point.y + Places.BESIDE[name].y };
    const middle = { x: Look.FIELD.width / 2, y: Look.FIELD.height / 2 - 60 };
    if (name === 'router') return middle;
    if (name === 'internet') return { x: middle.x, y: Look.FIELD.height - 46 };
    const order = this.keys.indexOf(name);
    if (order < 0) return middle;
    const spot = Places.SPOTS[order % Places.SPOTS.length];
    return { x: middle.x + spot[0] * Places.STEP.x, y: middle.y + spot[1] * Places.STEP.y };
  }

  put(name, x, y) {
    const point = this.anchors[name] || { x: 0, y: 0 };
    this.places[name] = [Math.round((x - point.x) * 10) / 10, Math.round((y - point.y) * 10) / 10];
  }

  payload() {
    return { places: this.places, looks: this.looks || {},
             field: [Look.FIELD.width, Look.FIELD.height] };
  }
}

class Castle {
  /** A castle: in the yard stand those online now. The rest are counted on the sign. */
  constructor(segment, devices, place, look) {
    this.segment = segment;
    this.known = devices.length;
    //: Every dweller, the dark ones too: not in the yard, but told among the details.
    this.all = devices;
    this.look = look || {};
    this.devices = Castle.sorted(devices.filter((device) => device.online && !device.hidden),
                                 this.look.sort);
    this.place = place;
    //: Where the road comes into the walls: see Roadwork.gate(). None while no road leads here.
    this.gate = null;
    const count = Math.max(this.devices.length, 1);
    this.columns = this.look.columns || Math.max(1, Math.ceil(count / Look.COLUMN_ROWS));
    this.rows = Math.max(1, Math.ceil(count / this.columns));
  }

  /** The order of houses in a yard: as they came, by name, by address or by kind. */
  static sorted(devices, sort) {
    const seat = (device) => (device.seats.find((one) => one.online) || device.seats[0] || {}).ip || '';
    const number = (ip) => ip.split('.').reduce((sum, part) => sum * 256 + Number(part), 0);
    const copy = [...devices];
    if (sort === 'name') return copy.sort((one, other) => Castle.label(one).localeCompare(Castle.label(other)));
    if (sort === 'address') return copy.sort((one, other) => number(seat(one)) - number(seat(other)));
    if (sort === 'kind') {
      const kind = (device) => say(`kind.${device.kind || 'house'}`);
      return copy.sort((one, other) => kind(one).localeCompare(kind(other)));
    }
    return copy;
  }

  get size() {
    if (this.look.folded) return { width: 210, height: 64 };
    return {
      width: this.columns * Look.ROW.width + Look.MARGIN * 2 + 16,
      height: this.rows * Look.ROW.height + Look.MARGIN * 2 + 16,
    };
  }

  get box() {
    const size = this.size;
    return { x: this.place.x - size.width / 2, y: this.place.y - size.height / 2, ...size };
  }

  draw(page) {
    const box = this.box;
    const group = Svg.el('g', { class: 'castle' });
    // What is clicked is the yard: a rectangle of its own, see-through under the picture of the walls.
    group.append(Svg.el('rect', { ...box, fill: 'transparent' }));
    // What the network is stands in a dashed line on the grass: over the stone of the walls it would be lost.
    const around = Keep.AROUND.side;
    const line = { x: box.x - around, y: box.y - around, width: box.width + around * 2, height: box.height + around * 2,
                   fill: 'none' };
    if (this.segment.temporary) {
      group.append(Svg.el('rect', { ...line, stroke: Look.BOARD, 'stroke-width': 3, 'stroke-dasharray': '8 6' }));
    }
    // The yard beyond the gate has loose stones round it, since it is not ours.
    if (this.segment.outside) {
      group.append(Svg.el('rect', { ...line, stroke: Look.STONE, 'stroke-width': 4, 'stroke-dasharray': '3 6' }));
    }
    group.append(Gallery.picture(Keep, { box, gate: this.gate, colour: this.segment.colour }));
    // A castle is moved by its name alone: the yard itself is clicked, and a click inside it
    // must not turn into a move.
    const name = page.board(this.place.x, box.y - Castle.PLATE, this.heading(), this.segment.colour);
    name.setAttribute('data-move', this.segment.key);
    name.classList.add('held');
    group.append(name);
    group.addEventListener('pointerenter', () => page.hint.show(this.tell()));
    group.addEventListener('pointerleave', () => page.hint.hide());
    group.addEventListener('click', () => page.showSegment(this.segment.key));
    group.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      event.stopPropagation();
      page.menu.show(page.spot(event), this.segment.title, page.castleMenu(this));
    });
    return group;
  }

  /** The words on the castle's board: its name, its network, who is home. */
  heading() {
    return `${this.segment.title} · ${Castle.shortNet(this.segment.network)}`
      + ` · ${say('castle.count', { here: this.devices.length, all: this.known })}`;
  }

  //: So high above the yard hangs the board with the name.
  static PLATE = 34;

  /** The board with the name: it may well be wider than the castle. */
  plate() {
    return MapPage.boardBox(this.place.x, this.box.y - Castle.PLATE, this.heading());
  }

  /** The yard, its walls and its towers: what the fog covers. The board with the name stays above the fog. */
  area() {
    const { x, y, width, height } = this.box;
    const { side, top } = Keep.AROUND;
    return { x: x - side, y: y - top, width: width + side * 2, height: height + top + side };
  }

  /** Where the house of the n-th device stands in the yard: houses and the fog's windows share it. */
  spot(order) {
    const column = Math.floor(order / this.rows);
    const row = order % this.rows;
    return { x: this.box.x + Look.MARGIN + 8 + column * Look.ROW.width,
             y: this.box.y + Look.MARGIN + 8 + row * Look.ROW.height };
  }

  /** A device's row in the yard, for a window in the fog; null when the yard shows no houses. */
  rowOf(key) {
    const order = this.look.folded ? -1 : this.devices.findIndex((device) => device.key === key);
    if (order < 0) return null;
    const at = this.spot(order);
    return { x: at.x - 5, y: at.y - 4, width: Look.ROW.width - 6, height: Look.ROW.height };
  }

  /** The network in a heading: a /24 reads as "192.168.20.x", the rest stands as it is. */
  static shortNet(network) {
    const [base, bits] = String(network).split('/');
    return bits === '24' ? base.replace(/\.\d+$/, '.x') : network;
  }

  houses(page) {
    const box = this.box;
    const group = Svg.el('g');
    if (this.look.folded) return group;
    this.devices.forEach((device, order) => {
      const { x, y } = this.spot(order);
      const house = Svg.el('g', { class: 'house', 'data-device': device.key });
      // A device that also stands in another subnet has the shadow of the same house behind
      // it, in that subnet's colour. It is not in two places by halves: it is wholly in both,
      // and one of the two is where its owner will go looking for it.
      for (const [step, key] of device.homes.filter((one) => one !== this.segment.key)
        .slice(0, 2).entries()) {
        const shift = (step + 1) * 5;
        house.append(Svg.el('rect', {
          x: x - 2 + shift, y: y - 2 - shift, width: 28, height: 28, rx: 3, fill: Look.YARD,
          stroke: page.colourOf(key), 'stroke-width': 2,
        }));
      }
      house.append(
        page.sprites.node(device.kind, x, y, Look.HOUSE),
        Svg.el('text', {
          x: x + 30, y: y + 14, 'text-anchor': 'start', 'dominant-baseline': 'central',
          'font-family': 'ui-monospace, monospace', 'font-size': 13, fill: Look.INK,
        }),
      );
      house.lastChild.textContent = Castle.label(device);
      // Only those online stand in a yard, so there is nothing to mark and no need. A pinned
      // house, though, stays on the map when dark: it alone asks for a frame.
      if (!device.online) {
        house.append(Svg.el('rect', {
          x: x - 2, y: y - 2, width: 28, height: 28, fill: 'none', rx: 3,
          stroke: Look.FOG, 'stroke-width': 2, 'stroke-dasharray': '3 3',
        }));
      }
      house.addEventListener('pointerenter', () => {
        page.hint.show(page.aboutDevice(device));
        page.together(device.key, true);
      });
      house.addEventListener('pointerleave', () => {
        page.hint.hide();
        page.together(device.key, false);
      });
      house.addEventListener('click', (event) => {
        event.stopPropagation();
        page.showDevice(device);
      });
      if (page.found.has(device.key)) {
        house.append(Svg.el('rect', {
          x: x - 3, y: y - 3, width: 30, height: 30, fill: 'none',
          stroke: Look.GOLD, 'stroke-width': 3, rx: 4,
        }));
      }
      group.append(house);
    });
    return group;
  }

  /** A house's caption: its name, or failing that its number inside its own network. */
  static label(device) {
    if (device.name) return device.name.length > 17 ? `${device.name.slice(0, 16)}…` : device.name;
    const seat = device.seats.find((one) => one.online) || device.seats[0];
    return seat ? `·${seat.ip.split('.').pop()}` : say('device.nameless');
  }

  tell() {
    const vlan = this.segment.vlan ? `VLAN ${this.segment.vlan}, ` : '';
    return `${this.segment.title}: ${vlan}${this.segment.network}. `
      + say('castle.online', { here: this.devices.length, all: this.known });
  }
}

class Roadwork {
  //: How far a barrier stands from a castle's gate: closer, the walls would hide it.
  static ASIDE = 14;

  /**
   * One road from a castle to the router's square. What it lets through is on the sign. `crossings` are the places it
   * goes over another road by a bridge.
   */
  static draw(corridor, page, crossings) {
    const width = Look.widest(corridor.ways);
    const style = Look.lane(width, page.access);
    if (!style) return null;
    const tight = Look.RANK[Math.max(...corridor.ways
      .map((way) => Look.RANK.indexOf(way.road.width)).filter((rank) => rank >= 0))];
    const walled = corridor.castle instanceof Castle;
    const points = walled ? Roadwork.inside(corridor.spine) : corridor.spine;
    // Moss is a finding, and goes when findings are taken off the map.
    const dead = page.layers.notes && corridor.ways.every((way) => way.road.dead);
    const group = Svg.el('g', { class: 'lane', 'data-road': corridor.key });
    group.append(...(style.unread ? Roadwork.unread(points, style.size, dead, crossings) : [
      // The line under the picture is what the pointer finds.
      Roadwork.path(points, 'transparent', style.size + 5),
      Gallery.picture(Road, points, style.size, dead, crossings),
    ]));
    if (!walled) group.append(Roadwork.threshold(points[0], points[1], style.size));
    if (page.access === 'barriers') {
      group.append(Roadwork.barrier(walled ? Roadwork.shifted(corridor.spine, Roadwork.ASIDE) : points, style.size, tight));
    }
    if (page.access === 'flags') group.append(Roadwork.mark(points[1], Look.tone(tight)));
    const plain = corridor.ways.find((way) => way.road.byDefault);
    if (plain) page.groups.notes.append(Roadwork.flag(points[1]));
    // A sign of a narrow road is the subnet's own business: it shows when the subnet is clicked.
    const sign = page.watching === corridor.key ? Roadwork.sign(corridor, page) : '';
    if (sign) {
      const spot = Roadwork.signSpot(corridor.spine);
      // A sign of several lines grows downwards, so it is lifted by the extra lines.
      spot[1] -= (MapPage.wrap(sign).length - 1) * MapPage.LINE;
      page.groups.notes.append(page.board(spot[0], spot[1], sign, Look.ROAD_EDGE));
    }
    group.addEventListener('pointerenter', () => page.hint.show(page.aboutCastleRoads(corridor)));
    group.addEventListener('pointerleave', () => page.hint.hide());
    group.addEventListener('click', () => page.book.tell('roads', corridor.key));
    group.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      event.stopPropagation();
      page.menu.show(page.spot(event), say('road.of', { title: corridor.title }),
                     page.roadMenu(corridor));
    });
    return group;
  }

  /** The sign by a road: its narrowest point, when that point is one nameable house. */
  static sign(corridor, page) {
    const narrow = corridor.ways.find((way) => way.road.width === 'ports' && way.road.only);
    if (!narrow) return '';
    const other = narrow.way === 'out' ? narrow.road.target : narrow.road.source;
    const ports = Roadwork.ports(narrow.road);
    const where = say(narrow.way === 'out' ? 'road.to' : 'road.from',
                      { title: page.titleOf(other) });
    return `${where}: ${narrow.road.only}${ports ? `, ${ports}` : ''}`;
  }

  /**
   * Every port on the sign, not one left out. The sign grows to two lines, which beats an ellipsis.
   *
   * "Every port" arrives from the server already in words, so that is what it is compared
   * against: the page asks for its own language, and both say it out of the same dictionary.
   */
  static ports(road) {
    const said = [];
    for (const opening of road.openings) {
      const port = opening.ports === say('space.any-port') ? opening.protocol : opening.ports;
      if (!said.includes(port)) said.push(port);
    }
    return said.join(', ');
  }

  /** The sign stands at the castle's own gate, along its road, not in the middle of a field. */
  static signSpot(points) {
    const from = points[0];
    const to = points[1];
    const part = (one, other) => one + (other - one) * 0.62;
    if (from.y === to.y) return [part(from.x, to.x), from.y - 42];
    return [from.x + 104, part(from.y, to.y) - 13];
  }

  /** The dark threshold where a road starts with no castle round it: at the pier. */
  static threshold(at, towards, size) {
    const flat = at.y === towards.y;
    const long = size + 10;
    return Svg.el('rect', {
      x: at.x - (flat ? 7 : long / 2), y: at.y - (flat ? long / 2 : 7),
      width: flat ? 14 : long, height: flat ? long : 14, fill: Look.DARK,
    });
  }

  /**
   * Where a road comes into the walls of its castle: which wall, where on it, and how wide a gate it needs. A castle's
   * walls cannot be painted without it, and only the road knows.
   */
  static gate(corridor, access) {
    const style = Look.lane(Look.widest(corridor.ways), access);
    if (!style) return null;
    const { x, y } = corridor.spine[0];
    const wide = Road.wide(style.size);
    if (corridor.flat) return { side: corridor.side > 0 ? 'left' : 'right', at: y, wide };
    return { side: corridor.side > 0 ? 'top' : 'foot', at: x, wide };
  }

  /** The ground a road takes, piece by piece: whatever finds its place by itself keeps off it. */
  static ground(corridor, access) {
    const style = Look.lane(Look.widest(corridor.ways), access);
    if (!style) return [];
    const half = Road.wide(style.size) / 2;
    return Bridges.segments(corridor.spine).map(({ from, to }) => ({
      x: Math.min(from.x, to.x) - half, y: Math.min(from.y, to.y) - half,
      width: Math.abs(to.x - from.x) + half * 2, height: Math.abs(to.y - from.y) + half * 2 }));
  }

  /** A road's points with its start moved along it: `by` is how far, towards the square; below zero is back. */
  static shifted(points, by) {
    const [at, next] = points;
    const way = { x: Math.sign(next.x - at.x), y: Math.sign(next.y - at.y) };
    return [{ x: at.x + way.x * by, y: at.y + way.y * by }, ...points.slice(1)];
  }

  /** A castle's road starts inside its walls: under the gate there is a road, not grass. */
  static inside(points) {
    return Roadwork.shifted(points, -Look.MARGIN);
  }

  static path(points, stroke, wide, dash = '') {
    return Svg.el('path', { d: Roadwork.line(points), fill: 'none', stroke, 'stroke-width': wide,
                            'stroke-dasharray': dash, 'stroke-linejoin': 'round' });
  }

  /**
   * A road with a rule nobody could read. It is grey and broken, and no cobbles are laid on it: they would say the map
   * knows what may pass here. Its bridges are plain planks for the same reason.
   */
  static unread(points, size, dead, crossings) {
    return [Roadwork.bridges(crossings), Roadwork.path(points, Look.ROAD_EDGE, size + 5), Roadwork.path(points, Look.FOG, size, '5 6'),
            dead ? Roadwork.path(points, Look.MOSS, size, '3 12') : null].filter(Boolean);
  }

  /** The barrier at a gate: wide open, half down for "ports only", or grey for "unread". */
  static barrier(points, size, width) {
    const at = points[0];
    const flat = at.y === points[1].y;
    const long = size + 14;
    const thick = 7;
    const group = Svg.el('g');
    group.append(Svg.el('rect', {
      x: at.x - (flat ? thick / 2 : long / 2), y: at.y - (flat ? long / 2 : thick / 2),
      width: flat ? thick : long, height: flat ? long : thick, fill: Look.tone(width),
      stroke: Look.DARK, 'stroke-width': 2,
    }));
    if (width === 'ports') {
      const step = flat ? { x: 0, y: long / 3 } : { x: long / 3, y: 0 };
      for (let part = 0; part < 2; part += 1) {
        group.append(Svg.el('rect', {
          x: at.x - (flat ? thick / 2 : long / 2) + step.x * (part * 2 + 1),
          y: at.y - (flat ? long / 2 : thick / 2) + step.y * (part * 2 + 1),
          width: flat ? thick : long / 3, height: flat ? long / 3 : thick, fill: '#f6edd8',
        }));
      }
    }
    return group;
  }

  /** An access flag: the colour says what the width says, while the road stays the same. */
  static mark(at, colour) {
    const group = Svg.el('g');
    group.append(
      Svg.el('rect', { x: at.x + 12, y: at.y - 32, width: 3, height: 32, fill: Look.DARK }),
      Svg.el('polygon', {
        points: `${at.x + 15},${at.y - 32} ${at.x + 33},${at.y - 25} ${at.x + 15},${at.y - 18}`,
        fill: colour,
      }),
    );
    return group;
  }

  static flag(at) {
    const group = Svg.el('g');
    group.append(
      Svg.el('rect', { x: at.x - 26, y: at.y - 34, width: 3, height: 34, fill: Look.DARK }),
      Svg.el('polygon', {
        points: `${at.x - 23},${at.y - 34} ${at.x - 5},${at.y - 27} ${at.x - 23},${at.y - 20}`,
        fill: '#d32f2f',
      }),
    );
    return group;
  }

  static line(points) {
    return points.map((point, order) => `${order ? 'L' : 'M'} ${point.x} ${point.y}`).join(' ');
  }

  static bridges(marks) {
    const group = Svg.el('g');
    for (const mark of marks) {
      const deck = Bridges.deck(mark);
      group.append(Svg.el('rect', {
        x: deck.x, y: deck.y, width: deck.width, height: deck.height,
        fill: '#c9a063', stroke: Look.ROAD_EDGE, 'stroke-width': 2,
      }));
      const rail = (offset) => (deck.flat
        ? Svg.el('rect', { x: deck.x, y: deck.y + offset, width: deck.width, height: 3, fill: '#7a5230' })
        : Svg.el('rect', { x: deck.x + offset, y: deck.y, width: 3, height: deck.height, fill: '#7a5230' }));
      group.append(rail(2), rail((deck.flat ? deck.height : deck.width) - 5));
    }
    return group;
  }
}

class Hint {
  constructor(node, field) {
    this.node = node;
    this.field = field;
    this.at = { x: 0, y: 0 };
    field.addEventListener('pointermove', (event) => {
      const box = field.getBoundingClientRect();
      this.at = { x: event.clientX - box.left + 14, y: event.clientY - box.top + 14 };
      if (!this.node.hidden) this.place();
    });
  }

  show(words) {
    if (!words) return;
    this.node.textContent = words;
    this.node.hidden = false;
    this.place();
  }

  place() {
    this.node.style.left = `${Math.min(this.at.x, this.field.clientWidth - 350)}px`;
    this.node.style.top = `${this.at.y}px`;
  }

  hide() {
    this.node.hidden = true;
  }
}

class Fog {
  //: The fog's own colour: the night over a network one may not reach.
  static COLOUR = '#1d2430';
  static OPACITY = 0.72;

  /** A dark cover with windows cut out of it: the machines one may reach show through. */
  static dark(area, holes) {
    if (!holes.length) {
      return Svg.el('rect', { ...area, fill: Fog.COLOUR, opacity: Fog.OPACITY, rx: 6 });
    }
    const ring = (box) => `M${box.x} ${box.y}h${box.width}v${box.height}h${-box.width}Z`;
    return Svg.el('path', { d: [area, ...holes].map(ring).join(' '), fill: Fog.COLOUR,
                            opacity: Fog.OPACITY, 'fill-rule': 'evenodd' });
  }

  /** Stripes: the whole network, but only some of its doors. */
  static striped(area) {
    return Svg.el('rect', { ...area, fill: 'url(#fog-stripes)', rx: 6 });
  }

  static stripes() {
    return Svg.el('defs', {},
      Svg.el('pattern', { id: 'fog-stripes', width: 14, height: 14, patternUnits: 'userSpaceOnUse',
                          patternTransform: 'rotate(45)' },
      Svg.el('rect', { x: 0, y: 0, width: 7, height: 14, fill: Fog.COLOUR, opacity: Fog.OPACITY })));
  }
}

class Menu {
  /**
   * The right-click menu: "do this to that", without taking one's eyes off the map.
   *
   * An item is a button with a deed. An item with a nest opens a second leaf beside it: that
   * way a set of three dozen icons does not cover the map itself.
   */
  constructor(field) {
    this.field = field;
    this.node = null;
    field.addEventListener('pointerdown', (event) => {
      if (this.node && !this.node.contains(event.target)) this.hide();
    });
  }

  show(at, title, items) {
    this.hide();
    const node = document.createElement('div');
    node.className = 'menu';
    const head = document.createElement('p');
    head.className = 'head';
    head.textContent = title;
    node.append(head, ...items.map((item) => this.line(item)));
    node.style.left = `${Math.min(at.x, this.field.clientWidth - 240)}px`;
    node.style.top = `${Math.min(at.y, Math.max(12, this.field.clientHeight - 60))}px`;
    this.field.append(node);
    this.node = node;
  }

  line(item) {
    if (item.split) {
      const rule = document.createElement('hr');
      return rule;
    }
    if (item.field) {
      const row = document.createElement('div');
      row.className = 'naming';
      const input = document.createElement('input');
      input.type = 'text';
      input.value = item.field.value || '';
      input.placeholder = item.label;
      input.maxLength = 48;
      const done = () => { this.hide(); item.field.run(input.value.trim()); };
      input.addEventListener('keydown', (event) => { if (event.key === 'Enter') done(); });
      const save = document.createElement('button');
      save.type = 'button';
      save.textContent = say('menu.ok');
      save.addEventListener('click', done);
      row.append(input, save);
      return row;
    }
    const button = document.createElement('button');
    button.type = 'button';
    button.textContent = item.label + (item.nest ? ' ›' : '');
    if (item.on) button.classList.add('on');
    button.addEventListener('click', () => {
      if (item.nest) {
        this.nest(button, item.nest());
        return;
      }
      this.hide();
      item.run();
    });
    return button;
  }

  nest(button, content) {
    const older = this.node.querySelector('.nest');
    if (older) older.remove();
    const box = document.createElement('div');
    box.className = 'nest';
    box.append(content);
    button.after(box);
  }

  hide() {
    if (this.node) this.node.remove();
    this.node = null;
  }
}

class MapPage extends Page {
  constructor() {
    super();
    this.map = document.getElementById('map');
    this.field = document.querySelector('.field');
    this.hint = new Hint(document.getElementById('hint'), this.field);
    this.menu = new Menu(this.field);
    //: What the search asks for, and whom it has found: their houses are framed in gold.
    this.asked = '';
    this.found = new Set();
    //: What is known of the doors, see door(): what a knock found, why it failed, or that the map is knocking now.
    this.doors = new Map();
    //: The old snapshot that is asked for, by its name; "" for the present. Which one is shown the world itself says: World.past.
    this.at = '';
    //: How many times the map has been asked for, and the last asking: see load().
    Object.assign(this, { turn: 0, loading: null });
    //: The map always opens on the whole island: zoom is a passing thing, not worth remembering.
    this.zoom = 1;
    this.eye = { x: Look.FIELD.width / 2, y: Look.FIELD.height / 2 };
    //: Who sees the map, as the server keeps it; null while that is not known, or not this reader's to change.
    this.settings = null;
    this.book = new Book(this);
    this.details = this.book.details;
    this.eyes = '';
    //: The subnet whose eyes the map looks through: its fog, its road signs. "" when none.
    this.watching = '';
    this.layers = { roads: true, devices: true, notes: true, carts: true };
    this.carts = [];
    //: The one cart the mouse holds — {key, node, since} — and when it let each one go. This
    //: lives on the page, not in the cart: a redraw builds them afresh, and a hold and a rest
    //: must both survive that.
    this.held = null;
    this.touched = new Map();
    this.access = MapPage.remembered('access', Look.SHOWS[0]);
    this.dragging = null;
    this.drawing = null;
    this.saving = null;
  }

  async start() {
    this.dress();
    if (!await this.pictures()) return;
    document.getElementById('refresh').addEventListener('click', () => this.refresh());
    document.getElementById('seek').addEventListener('input', (event) => this.seek(event.target.value));
    document.getElementById('shelf').addEventListener('change', (event) => {
      this.at = event.target.value;
      this.load();
    });
    document.getElementById('out').addEventListener('click', () => this.scale(1 / 1.2));
    document.getElementById('in').addEventListener('click', () => this.scale(1.2));
    document.getElementById('zoom').addEventListener('click', () => this.whole());
    this.told();
    await this.languages();
    this.map.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      this.menu.show(this.spot(event), say('map.title'), this.fieldMenu());
    });
    document.addEventListener('keydown', (event) => this.keys(event));
    this.watchPointer();
    await this.freshen(await this.load());
  }

  /**
   * Nothing on a schedule asks the router any more. So when somebody opens the map on a snapshot
   * the server calls old, or on none yet (503), the page asks for a fresh one, as the button does.
   */
  async freshen(failed) {
    if (failed === 503 || (this.world && this.world.refresh_on_open)) await this.refresh();
  }

  /**
   * In another language the page's own words are redressed first, then the server is asked
   * again: road widths, findings and notes are said by the server, and the two halves must
   * never end up in different languages.
   */
  async retell() {
    this.told();
    await this.load();
  }

  /** The address of the map, in the language of whoever is looking. */
  where(path) {
    const asked = new URLSearchParams({ lang: tongue.code });
    if (this.at) asked.set('at', this.at);
    return `${path}?${asked}`;
  }

  /**
   * The map from the server; the status it refused with, when it did. Another snapshot or another language may be asked for
   * while the answer is on its way: it is the last asking that is told, whichever answer comes last.
   */
  load() {
    this.turn += 1;
    this.loading = this.ask(this.turn, this.at);
    return this.loading;
  }

  async ask(turn, at) {
    let world;
    try {
      world = new World(await Api.request('GET', this.where('/api/map')), at);
    } catch (err) {
      return turn === this.turn ? this.refused(err) : this.loading;
    }
    if (turn !== this.turn) return this.loading;
    this.show(world);
    return 0;
  }

  /**
   * The map was not given. What is shown stays, and the shelf goes back to it: a snapshot that would not come is not the one
   * looked at. The list on the shelf is read again, for it may have offered what is no longer kept.
   */
  refused(err) {
    this.warn(err.message);
    if (!this.world) this.book.write(err);
    else if (this.at !== this.world.past) {
      this.at = this.world.past;
      this.shelf();
    }
    this.tellTime();
    return err.status;
  }

  /** Why nothing may be changed from where this reader is; empty when it may. */
  forbidden() {
    const { allowed, reason } = this.world.move;
    return allowed ? '' : say('move.not-allowed', { why: reason });
  }

  /** The world is another one, and everything is drawn and told anew. */
  show(world) {
    this.world = world;
    this.warn(this.forbidden());
    // Nobody can look through the eyes of what is not in this snapshot.
    if (!this.world.device(this.eyes)) this.eyes = '';
    if (!this.world.network(this.watching)) this.watching = '';
    this.places = new Places(this.world.layout.places, this.world.segments.map((one) => one.key));
    this.places.looks = { ...this.world.layout.looks };
    const size = this.world.layout.field;
    Look.FIELD = size && size.length === 2
      ? { width: size[0], height: size[1] } : { width: 1200, height: 860 };
    this.eye = { x: Look.FIELD.width / 2, y: Look.FIELD.height / 2 };
    document.body.classList.toggle('back', Boolean(this.world.past));
    this.tellTime();
    this.book.write();
    this.draw();
    this.book.retell();
    this.shelf();
    this.learnSettings();
  }

  /** Who may go where, by the addresses the rules open: see web/sight.js. Its words are the server's, in the page's language. */
  sight() {
    return new Sight(this.world, { anyPort: say('space.any-port'), anyProtocol: say('space.any') });
  }

  // --- drawing ----------------------------------------------------------------------------------
  draw() {
    // The buttons of the map are there before the map is.
    if (!this.world) return;
    cancelAnimationFrame(this.rolling);
    this.carts = [];
    this.found = new Set(this.sought(this.asked).map((device) => device.key));
    // The frame has the island's own shape: in any other the pointer would miss what it points at.
    document.documentElement.style.setProperty('--island', (Look.FIELD.width / Look.FIELD.height).toFixed(4));
    this.map.setAttribute('viewBox', this.viewBox());
    const groups = {
      island: Svg.el('g'), roads: Svg.el('g'), notes: Svg.el('g', { class: 'notes' }),
      castles: Svg.el('g'), devices: Svg.el('g'), carts: Svg.el('g'),
      // The fog is looked through, never clicked: a click on a dark network is a click on that
      // network — its heading, its walls, its houses — and turns the eyes to it.
      fog: Svg.el('g', { 'pointer-events': 'none' }),
    };
    this.groups = groups;
    const town = this.places.of('router');
    // A network that comes and goes is drawn as a tunnel — until somebody is known to be in
    // it. An occupied network one cannot see is the one thing a map must not do, and the
    // dashed line round its castle says "temporary" well enough.
    const empty = (segment) => segment.temporary
      && !this.world.devices.some((device) => this.livesIn(device, segment.key));
    this.castles = this.world.segments.filter((segment) => !empty(segment)).map((segment) => new Castle(
      segment, this.world.devices.filter((device) => this.livesIn(device, segment.key)),
      this.places.of(segment.key), this.look(segment.key)));
    this.settleCastles(town);
    const corridors = this.corridors(town);
    //: The roads as they lie on the map now: the book tells of one by the castle it leads to.
    this.lanes = corridors;
    this.settleStands(corridors, town);
    groups.island.append(...this.island(), this.grip());
    for (const segment of this.world.segments.filter(empty)) {
      groups.island.append(this.tunnel(segment, town));
    }
    groups.island.append(this.pier(town), this.town(town, corridors));
    const bridges = Bridges.find(corridors);
    corridors.forEach((corridor, order) => {
      const road = Roadwork.draw(corridor, this, bridges.filter((mark) => mark.over === order));
      if (road) groups.roads.append(road);
    });
    for (const castle of this.castles) {
      groups.castles.append(castle.draw(this));
      groups.devices.append(castle.houses(this));
    }
    groups.castles.append(this.noticeBoard(this.places.of('notices')),
                          this.forge(this.places.of('forge')),
                          this.signpost(this.places.of('signpost')),
                          this.containerStack(this.places.of('docker')),
                          this.storyBook(this.places.of('story')),
                          this.guidePost(this.places.of('guide')),
                          this.gatehouse(this.places.of('gate')));
    if (this.layers.carts) groups.carts.append(...this.harness(corridors));
    if (this.eyes || this.watching) groups.fog.append(...this.fog(), ...this.pinned());
    if (!this.layers.roads) groups.roads.classList.add('gone');
    if (!this.layers.devices) groups.devices.classList.add('gone');
    if (!this.layers.notes) groups.notes.classList.add('gone');
    // Findings above the castles: a flag and a sign must be seen, not hide behind a wall.
    this.map.replaceChildren(groups.island, groups.roads, groups.castles, groups.devices,
                             groups.carts, groups.notes, groups.fog);
    this.signs = [...groups.notes.querySelectorAll('.sign')];
    if (this.carts.length) this.rolling = requestAnimationFrame(() => this.roll());
  }

  /**
   * A castle nobody moved keeps to the grass, walls and towers and all, and off its neighbours: it grows with the number
   * of houses. From the top of the map down, so that a tall one moves those below it, not itself.
   */
  settleCastles(town) {
    const { width, height } = Corridor.TOWN;
    const room = new Room(Look.land(Look.SHORE + Look.BEACH), [{ x: town.x - width / 2, y: town.y - height / 2, width, height }]);
    const byKey = new Map(this.castles.map((castle) => [castle.segment.key, castle]));
    const names = [...byKey.keys()].sort((one, other) => this.places.byDefault(one).y - this.places.byDefault(other).y);
    this.places.settle(names, room, (name, at) => {
      byKey.get(name).place = at;
      return byKey.get(name).area();
    });
    for (const [name, castle] of byKey) castle.place = this.places.of(name);
  }

  //: The stands by the names their places are saved under. The first have the first say where there is little room.
  static STANDS = { notices: NamesStand, forge: IronStand, signpost: WorldStand, story: BookStand, guide: RobotStand,
                    docker: DockerStand, gate: GateStand };

  /** Every stand is beside something and goes where that goes; one nobody moved keeps off the castles and the roads. */
  settleStands(corridors, town) {
    const square = this.square();
    const [right, top, foot] = [town.x + square.width / 2, town.y - square.height / 2, town.y + square.height / 2];
    const pier = this.places.of(this.world.ends.internet);
    this.places.beside('notices', { x: right, y: foot });
    this.places.beside('forge', { x: right, y: top });
    this.places.beside('signpost', pier);
    this.places.beside('docker', this.dockerCorner(town, square));
    this.places.beside('story', pier);
    this.places.beside('guide', pier);
    this.places.beside('gate', this.gateCorner(town, square));
    const room = new Room(Look.land(Look.SHORE), [
      { x: right - square.width, y: top, ...square },
      { x: pier.x - 30, y: pier.y - 18, width: 270, height: 40 },
      ...this.castles.flatMap((castle) => [castle.area(), castle.plate()]),
      ...corridors.flatMap((corridor) => Roadwork.ground(corridor, this.access)),
    ]);
    this.places.settle(Object.keys(MapPage.STANDS), room, (name, at) => MapPage.STANDS[name].ground(at));
  }

  /**
   * A house stands in the yard of every subnet it lives in — in all of them at once, not in
   * one with strings tied to the rest. Which is the truth about a netmapped phone: it holds
   * an address in the tunnel and wears another one everywhere else, and both are it.
   */
  livesIn(device, key) {
    return device.homes.includes(key)
      || (!device.homes.length && device.seats.some((seat) => seat.segment === key));
  }

  island() {
    return [
      Svg.el('rect', { x: 0, y: 0, ...Look.FIELD, fill: Look.SEA }),
      Svg.el('rect', { ...Look.land(Look.SHORE), fill: Look.SAND, rx: 18 }),
      Svg.el('rect', { ...Look.land(Look.SHORE + Look.BEACH), fill: Look.GRASS, rx: 14 }),
    ];
  }

  /**
   * The corner of the island it is dragged by. A bigger island means more room for castles,
   * and the layout does not shift for it: things stay where they stood.
   */
  grip() {
    const field = Look.FIELD;
    const x = field.width - Look.SHORE - 34;
    const y = field.height - Look.SHORE - 94;
    const group = Svg.el('g', { class: 'grip', 'data-grip': 'island' });
    group.append(
      Svg.el('rect', { x, y, width: 34, height: 34, fill: Look.SAND, stroke: Look.ROAD_EDGE, 'stroke-width': 2 }),
      Svg.el('rect', { x: x + 7, y: y + 20, width: 20, height: 3, fill: Look.ROAD_EDGE }),
      Svg.el('rect', { x: x + 14, y: y + 13, width: 13, height: 3, fill: Look.ROAD_EDGE }),
      Svg.el('rect', { x: x + 21, y: y + 6, width: 6, height: 3, fill: Look.ROAD_EDGE }),
    );
    group.addEventListener('pointerenter', () => this.hint.show(say('island.drag')));
    group.addEventListener('pointerleave', () => this.hint.hide());
    return group;
  }

  corridors(town) {
    const found = new Map();
    for (const castle of this.castles) {
      const corridor = new Corridor(castle, town);
      corridor.key = castle.segment.key;
      corridor.title = castle.segment.title;
      found.set(castle.segment.key, corridor);
    }
    const pier = new Corridor(this.pierNode(), town);
    pier.key = this.world.ends.internet;
    pier.title = say('pier.title');
    found.set(pier.key, pier);
    for (const road of this.world.roads) {
      if (road.target === this.world.ends.router || road.width === 'shut') continue;
      const from = found.get(road.source);
      const to = found.get(road.target);
      if (from) from.add(road, 'out');
      if (to) to.add(road, 'in');
    }
    const corridors = [...found.values()].filter((corridor) => corridor.ways.length);
    this.townSize = Corridor.gates(corridors);
    for (const corridor of corridors) {
      if (corridor.castle instanceof Castle) corridor.castle.gate = Roadwork.gate(corridor, this.access);
    }
    return corridors;
  }

  pierNode() {
    const place = this.places.of(this.world.ends.internet);
    return { place, box: { x: place.x - 60, y: place.y - 26, width: 120, height: 52 } };
  }

  /** The router's square with the Guardian in its middle: see web/plaza.js. */
  town(at, corridors) {
    const box = Plaza.box(at, this.square());
    const size = Canvas.SIZE;
    const picture = Gallery.picture(Plaza, box, Plaza.gates(corridors, this.access));
    this.guardian = { at: Guardian.sight(box), pupil: picture.querySelector('.pupil'), lid: picture.querySelector('.shut') };
    const group = Svg.el('g', { class: 'held', 'data-move': 'router' },
      Svg.el('rect', { x: box.left * size, y: box.top * size, width: (box.right - box.left) * size,
                       height: (box.foot - box.top) * size, fill: 'transparent' }),
      picture,
      this.board(at.x, (box.y + Plaza.LABEL) * size, say('town.router'), Plaza.BOARD));
    group.addEventListener('pointerenter', () => this.hint.show(say('town.about')));
    group.addEventListener('pointerleave', () => this.hint.hide());
    group.addEventListener('click', () => this.book.tell('router'));
    group.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      event.stopPropagation();
      this.menu.show(this.spot(event), say('town.title'), this.townMenu());
    });
    return group;
  }

  /** The router's square: as wide and tall as the roads that come into it need, see Corridor.gates(). */
  square() {
    return this.townSize;
  }

  /**
   * A way from the island into a page of its own: every stand but the one of DSM's gate, which
   * is told in the book. It is a link, so it opens the way links do, and a right click brings
   * the link's own menu — open in a new tab, copy the address — rather than the field's. A text
   * (`text`) opens in the page's language and in a tab of its own: a text has no way back to
   * the map.
   *
   * Each stands beside what it belongs to, follows it, and can be dragged aside (`move` names
   * its place). Once the mouse moves the pointer is captured, and a drag never turns into a
   * click on the link.
   */
  wayIn({ href, text, move, about }, ...parts) {
    const link = Svg.el('a', { href: text ? tongue.href(href) : href, target: text && '_blank',
                               rel: text && 'noopener', class: 'way-in', 'data-move': move }, ...parts);
    link.addEventListener('pointerenter', () => this.hint.show(about));
    link.addEventListener('pointerleave', () => this.hint.hide());
    link.addEventListener('contextmenu', (event) => event.stopPropagation());
    return link;
  }

  /**
   * A stand's parts, for the link or the group that holds them: what the pointer finds, the picture, and the words over
   * it. `state` is what is drawn on the stand besides: see Stand.
   */
  static stand(Kind, at, { title, lines = [], ...state }) {
    const foot = Kind.foot(at);
    return [Svg.el('rect', { ...Kind.box(at), fill: 'transparent' }), Gallery.picture(Kind, foot, state),
            ...new Kind(foot, state).words(title, lines)];
  }

  /**
   * The names the router answers for himself, by his square: they lead to their page.
   *
   * The stand is on the grass off the lower right corner of his square, and goes where the square
   * goes. Inside the square it would end up under the carts that ride round it: covered, with
   * its clicks taken by them. Roads leave the square from its sides, not from its corners — but
   * a road may still bend past, so the stand can be dragged aside, and it stays where it was
   * put, beside the square.
   */
  noticeBoard(at) {
    return this.wayIn({ href: '/names.html', move: 'notices', about: say('town.board.about') },
                      ...MapPage.stand(NamesStand, at, { title: say('town.board') }));
  }

  /**
   * What the machines are made of, off the upper right corner of the router's square: the way to the
   * page of cards of characteristics. An anvil and a hammer: hardware is iron, and in Russian it is
   * called just that.
   */
  forge(at) {
    return this.wayIn({ href: '/specs.html', move: 'forge', about: say('town.forge.about') },
                      ...MapPage.stand(IronStand, at, { title: say('town.forge') }));
  }

  /** The yard of the house the map itself lives in, found by the map's own address; or null. */
  homeCastle() {
    const here = this.world.here;
    const home = here ? this.world.dweller(here) : null;
    const seat = home ? home.seats.find((one) => one.ip === here) : null;
    return seat ? this.castles.find((one) => one.segment.key === seat.segment) || null : null;
  }

  /**
   * Where Docker's stand is: by the lower left corner of the yard of the house the map itself
   * lives in, since that is the host the containers are counted on. A map that cannot tell its
   * own house puts the stand by the router's square instead of nowhere.
   */
  dockerCorner(town, square) {
    const castle = this.homeCastle();
    if (castle) {
      const box = castle.box;
      return { x: box.x, y: box.y + box.height };
    }
    return { x: town.x - square.width / 2, y: town.y + square.height / 2 };
  }

  /**
   * Where the stand of DSM's gate is: beside the same yard, a little above its top, for DSM's gate is
   * the gate of the house the map lives in. The road's sign takes the space along the road below
   * the yard, and Docker's stand its lower left; the signs of a neighbour's road often stand level
   * with the yard, so this stand rises above them, but not past the grass. It keeps clear of the
   * castle's tower and of the board with its name. The right side is the stand's; the left, when
   * the yard leaves no room before the shore. A map that cannot tell its house puts the stand by
   * the router's square.
   */
  gateCorner(town, square) {
    const wide = GateStand.box({ x: 0, y: 0 }).width;
    const castle = this.homeCastle();
    if (!castle) {
      return { x: town.x - square.width / 2 - MapPage.GATE.clear - wide, y: town.y - square.height / 2 - MapPage.GATE.foot };
    }
    const box = castle.box;
    const board = castle.plate();
    const right = Math.max(box.x + box.width + Keep.AROUND.side, board.x + board.width) + MapPage.GATE.clear;
    const left = Math.min(box.x - Keep.AROUND.side, board.x) - MapPage.GATE.clear - wide;
    const room = right + wide <= Look.FIELD.width - Look.SHORE - Look.BEACH;
    return { x: room ? right : left, y: Math.max(box.y - MapPage.GATE.rise, Look.SHORE + 24) };
  }

  /**
   * What runs on the map's own host, by the yard of the house the map lives in: Docker's own picture
   * of it, shipping containers. The name on top counts the running ones. A red flag goes up when one
   * of them is unhealthy, when the snapshot is stale, or when there is none.
   *
   * It leads to the page of containers, as the stands of names and of hardware lead to theirs.
   */
  containerStack(at) {
    const docker = this.world.docker || {};
    return this.wayIn({ href: '/docker.html', move: 'docker', about: this.aboutDocker(docker) },
                      ...MapPage.stand(DockerStand, at, {
                        title: say('docker.sign', { running: docker.missing ? '?' : docker.running }),
                        flag: Boolean(docker.missing || docker.stale || docker.unhealthy) }));
  }

  /** What Docker's stand says under the pointer: counts, the snapshot's time, and any trouble. */
  aboutDocker(docker) {
    if (docker.missing) return say('docker.none');
    const words = [say('docker.about', { host: docker.host || '?', running: docker.running, idle: docker.idle,
                                         time: Page.clock(docker.taken) })];
    if (docker.stale) words.push(say('docker.stale'));
    if (docker.unhealthy) words.push(say('docker.unhealthy', { count: docker.unhealthy }));
    return words.join(' ');
  }

  //: The stand of DSM's gate: how many letters of a name fit a line, how far above the yard's top the stand rises and
  //: how clear of its neighbours it keeps, and where it is above the square when there is no yard to stand by.
  static GATE = { letters: 8, rise: 24, clear: 6, foot: 82 };

  /**
   * DSM's own gate on the NAS, by the yard of the house the map lives in. The router decides who
   * reaches the NAS; DSM's reverse proxy there asks again, name by name. The board says what DSM
   * changes: a lock for a name it turns some away from, an arrow for a name it leads on past a road
   * the router keeps shut, and how many names let in whoever the router lets in. A red flag goes up
   * for a way past the router, for a reading missing, stale or unclear, and for a firewall the map
   * cannot vouch for. A click tells the whole list in the book.
   *
   * With no reading the board says "?" and nothing else: a gate nobody has looked at is not an
   * open gate. Like every stand, it can be dragged aside.
   */
  gatehouse(at) {
    const gate = this.world.gate || { missing: 'gate.no-snapshot', doors: [], firewall: {} };
    const lines = this.gateLines(gate);
    const group = Svg.el('g', { class: 'way-in', 'data-move': 'gate' }, ...MapPage.stand(GateStand, at, {
      title: say('gate.sign'), lines: lines.map((line) => line.text),
      icons: lines.map((line) => line.icon), flag: this.gateTrouble(gate) }));
    group.addEventListener('pointerenter', () => this.hint.show(this.aboutGate(gate)));
    group.addEventListener('pointerleave', () => this.hint.hide());
    group.addEventListener('click', () => this.book.tell('gate'));
    return group;
  }

  /** The names on the board in four heaps: turned away, past the router, unclear, plain open. */
  static gateParts(gate) {
    const doors = gate.doors || [];
    const closed = doors.filter((door) => door.refuses.length);
    const past = doors.filter((door) => door.past.length);
    const unclear = doors.filter((door) => door.unclear.length || door.profile === 'unread');
    const open = doors.filter((door) => !closed.includes(door) && !past.includes(door) && !unclear.includes(door));
    return { closed, past, unclear, open };
  }

  /** At most three lines: the heaps that are not empty, a name when there is one, a count when more. */
  gateLines(gate) {
    if (gate.missing) return [{ icon: 'unknown', text: '?' }];
    const { closed, past, unclear, open } = MapPage.gateParts(gate);
    const suffix = MapPage.commonSuffix((gate.doors || []).map((door) => door.name));
    const { letters } = MapPage.GATE;
    const name = (doors) => {
      if (doors.length > 1) return `×${doors.length}`;
      const full = doors[0].name;
      const short = full.endsWith(suffix) && full.length > suffix.length ? full.slice(0, -suffix.length) : full;
      return short.length > letters ? `${short.slice(0, letters - 1)}…` : short;
    };
    return [
      ...(closed.length ? [{ icon: 'lock', text: name(closed) }] : []),
      ...(past.length ? [{ icon: 'arrow', text: name(past) }] : []),
      ...(unclear.length ? [{ icon: 'unknown', text: name(unclear) }] : []),
      { icon: 'open', text: say('gate.sign.open', { count: open.length }) },
    ].slice(0, Stand.LINES);
  }

  /**
   * The ending every name shares, from a dot: ".lan.example". The board has room for "vault",
   * not for "vault.lan.example"; the hint and the book say names in full.
   */
  static commonSuffix(names) {
    if (!names.length) return '';
    const split = names.map((name) => name.split('.').reverse());
    const shared = [];
    for (let part = 0; split.every((labels) => labels.length > part && labels[part] === split[0][part]); part += 1) {
      shared.unshift(split[0][part]);
    }
    return shared.length ? `.${shared.join('.')}` : '';
  }

  /** Whether the flag goes up: something on the board is a way past the router, or not known. */
  gateTrouble(gate) {
    if (gate.missing || gate.stale) return true;
    const { past, unclear } = MapPage.gateParts(gate);
    const wall = gate.firewall || {};
    return Boolean(past.length || unclear.length || wall.missing || wall.on);
  }

  /** Networks, each by its title, with the addresses when only part of a network is meant. */
  whoText(parts) {
    return parts.map((part) => (part.whole ? this.titleOf(part.segment)
      : `${this.titleOf(part.segment)} (${part.space})`)).join(', ');
  }

  /** What the stand of DSM's gate says under the pointer: what DSM changes, in a few sentences. */
  aboutGate(gate) {
    if (gate.missing) return `${say(gate.missing)} ${say('gate.about.click')}`;
    const { closed, past, unclear, open } = MapPage.gateParts(gate);
    const words = [say('gate.about')];
    for (const door of closed) words.push(say('gate.about.refuses', { name: door.name, who: this.whoText(door.refuses) }));
    for (const door of past) {
      words.push(say('gate.about.past', { name: door.name, to: this.titleOf(door.beyond), who: this.whoText(door.past) }));
    }
    if (unclear.length) words.push(say('gate.about.unclear', { names: unclear.map((door) => door.name).join(', ') }));
    words.push(say('gate.about.open', { count: open.length }), gate.wall);
    if (gate.stale) words.push(say('gate.stale'));
    words.push(say('gate.about.click'));
    return words.join(' ');
  }

  /** The whole list: every name DSM serves and what it does to who arrives. */
  tellGate() {
    const gate = this.world.gate || { missing: 'gate.no-snapshot', doors: [], firewall: {} };
    const tell = (...parts) => this.details.show({ face: Portrait.gate(), title: say('gate.head'), under: [Rows.words(say('gate.intro'))], parts });
    if (gate.missing) {
      tell(Rows.words(say(gate.missing)));
      return;
    }
    const { closed, past, unclear, open } = MapPage.gateParts(gate);
    const onward = gate.doors.filter((door) => !door.local && !door.past.length);
    const profile = (door) => (door.profile === 'unread' ? say('gate.profile.unread')
      : (door.profile || []).map(([action, source]) => `${action} ${source}`).join(', '));
    const beyond = (door) => (door.beyond ? this.titleOf(door.beyond) : say('gate.outside'));
    const heap = (title, doors, line) => (doors.length ? Rows.part(say(title), Rows.list(doors.map(line))) : '');
    tell(
      heap('gate.closed', closed, (door) => say('gate.line.refuses',
        { name: door.name, who: this.whoText(door.refuses), profile: profile(door) })),
      heap('gate.past', past, (door) => say('gate.line.past',
        { name: door.name, to: door.to, beyond: beyond(door), who: this.whoText(door.past) })),
      heap('gate.onward', onward, (door) => say('gate.line.onward', { name: door.name, to: door.to, beyond: beyond(door) })),
      heap('gate.unclear', unclear, (door) => say('gate.line.unclear', { name: door.name,
        why: door.profile === 'unread' ? say('gate.profile.unread')
          : say('gate.why.puzzle', { who: door.unclear.map((key) => this.titleOf(key)).join(', ') }) })),
      Rows.part(say('gate.open', { count: open.length }), Rows.words(open.map((door) => door.name).join(', ') || '—')),
      Rows.words(gate.wall, 'quiet'),
      Rows.words(`${say('gate.taken', { time: Page.clock(gate.taken) })}${gate.stale ? ` ${say('gate.stale')}` : ''}`, 'quiet'));
  }

  /**
   * What DSM on the NAS changes for one network, for the details of its yard and of its road: the
   * names that turn it away, and the names that lead it past a road the router keeps shut.
   */
  gateNotes(key) {
    const gate = this.world.gate;
    if (!gate || gate.missing) return [];
    const notes = [];
    for (const door of gate.doors) {
      const refused = door.refuses.find((part) => part.segment === key);
      if (refused) {
        notes.push(say('gate.note.refuses', { name: door.name, who: refused.whole ? say('gate.whole') : refused.space }));
      }
      const past = door.past.find((part) => part.segment === key);
      if (past) {
        notes.push(say('gate.note.past', { name: door.name, beyond: this.titleOf(door.beyond), to: door.to,
                                           who: past.whole ? say('gate.whole') : past.space }));
      }
    }
    return notes;
  }

  //: How many letters of a name fit an arrow of the stand by the pier.
  static ARROW_LETTERS = 9;

  /**
   * On the beach by the pier, where every road out of the network ends: the busiest far ends out in
   * the world — YouTube, Google — each on an arrow, the way a signpost names the towns down the
   * road. It leads to the page that lists them all.
   *
   * The names are the server's, reckoned as that page reckons them. An arrow with no name stays
   * blank: when the snapshot holds no connections there is nobody to point at, and a guessed name
   * would be worse than none.
   */
  signpost(at) {
    const most = MapPage.ARROW_LETTERS;
    const names = (this.world.signpost || []).slice(0, Stand.LINES)
      .map((name) => (name.length > most ? `${name.slice(0, most - 1)}…` : name));
    return this.wayIn({ href: '/houses.html', move: 'signpost', about: say('pier.signpost.about') },
                      ...MapPage.stand(WorldStand, at, { title: say('pier.signpost'), lines: names }));
  }

  /**
   * The whole network written down — subnets, devices and who may go where — the very text agents
   * read, /network.md: an open book by the pier.
   */
  storyBook(at) {
    return this.wayIn({ href: '/network.md', text: true, move: 'story', about: say('pier.story.about') },
                      ...MapPage.stand(BookStand, at, { title: say('pier.story') }));
  }

  /**
   * Where a reading agent starts, /llms.txt — what this map offers, in one short text: a robot by the
   * pier, beside the book that text sends its reader to first.
   */
  guidePost(at) {
    return this.wayIn({ href: '/llms.txt', text: true, move: 'guide', about: say('pier.guide.about') },
                      ...MapPage.stand(RobotStand, at, { title: say('pier.guide') }));
  }

  //: How often the Guardian blinks, and how long the blink lasts.
  static BLINK = { every: 5200, lasts: 120 };

  /**
   * Where the Guardian looks: at the nearest cart, and straight ahead when the roads empty. Every
   * road comes to his square anyway, so whoever rides, rides past him.
   *
   * The eye drifts rather than jumps: one that snapped from cart to cart would look like a fault,
   * not like watching.
   */
  watch(now) {
    if (!this.guardian) return;
    const { at, pupil, lid } = this.guardian;
    let near = null;
    let best = Infinity;
    for (const cart of this.carts) {
      const gap = Math.hypot(cart.spot.x - at.x, cart.spot.y - at.y);
      if (gap < best) {
        best = gap;
        near = cart.spot;
      }
    }
    const look = near && best > 1
      ? { x: ((near.x - at.x) / best) * Guardian.GAZE.x, y: ((near.y - at.y) / best) * Guardian.GAZE.y }
      : { x: 0, y: 0 };
    this.gaze = this.gaze || { x: 0, y: 0 };
    this.gaze.x += (look.x - this.gaze.x) * 0.1;
    this.gaze.y += (look.y - this.gaze.y) * 0.1;
    pupil.setAttribute('transform', `translate(${this.gaze.x.toFixed(1)} ${this.gaze.y.toFixed(1)})`);
    lid.setAttribute('visibility', (now % MapPage.BLINK.every) < MapPage.BLINK.lasts ? 'visible' : 'hidden');
  }

  pier(town) {
    const at = this.places.of(this.world.ends.internet);
    const group = Svg.el('g', { class: 'held', 'data-move': this.world.ends.internet });
    const planks = Svg.el('g');
    for (let step = 0; step < 5; step += 1) {
      planks.append(Svg.el('rect', { x: at.x - 30 + step * 13, y: at.y - 18, width: 9, height: 40, fill: '#a0732f' }));
    }
    group.append(planks, this.pierWords());
    group.addEventListener('pointerenter', () => this.hint.show(this.aboutSea()));
    group.addEventListener('pointerleave', () => this.hint.hide());
    group.addEventListener('click', () => this.book.tell('sea'));
    return group;
  }

  /** "The internet: way out only", beside the pier: the pier and the fog over it say it alike. */
  pierWords() {
    const at = this.places.of(this.world.ends.internet);
    return Svg.words(at.x + 130, at.y, say('pier.way-out'), { fill: '#eaf2ff', 'font-size': 16 });
  }

  /** A network that appears with the VPN is no castle but a tunnel to the router's square. */
  tunnel(segment, town) {
    const at = { x: town.x - 300, y: Look.FIELD.height - 96 };
    const group = Svg.el('g', { class: 'lane' });
    group.append(
      Svg.el('path', {
        d: `M ${town.x} ${town.y} L ${at.x} ${at.y}`, stroke: Look.DARK, 'stroke-width': 4,
        'stroke-dasharray': '10 8', fill: 'none',
      }),
      Svg.el('rect', { x: at.x - 22, y: at.y - 12, width: 44, height: 24, fill: Look.DARK }),
      Svg.words(at.x, at.y + 36, say('tunnel.title', { title: segment.title }),
                { fill: '#eaf2ff', 'font-size': 16 }),
    );
    group.addEventListener('pointerenter', () => this.hint.show(
      say('tunnel.about', { title: segment.title, network: segment.network })));
    group.addEventListener('pointerleave', () => this.hint.hide());
    group.addEventListener('click', () => this.book.tell('castle', segment.key));
    return group;
  }

  /** The set of pictures: a house by default, the rest a human picks themselves. */
  kinds(device) {
    const list = document.createElement('div');
    list.className = 'kinds';
    const pick = (kind, title) => {
      const button = Rows.button(title, () => this.remember(device, { kind }), (device.kind || '') === kind ? 'on' : '');
      button.prepend(this.sprites.icon(kind, 1.5));
      return button;
    };
    list.append(pick('', say('kind.plain')),
                ...this.sprites.sprites.kinds.map((kind) => pick(kind, say(`kind.${kind}`))));
    return list;
  }

  async remember(device, fields) {
    try {
      await Api.request('PUT', '/api/device', { device: device.key, ...fields });
    } catch (err) {
      this.warn(say('save.failed', { why: err.message }));
      return;
    }
    await this.load();
  }

  /**
   * The fog, through the eyes of a device or of a whole subnet: dark where it cannot go,
   * striped where it reaches a whole network on some ports only, and dark with windows where
   * it reaches only some machines — those machines show through. What decides is web/sight.js.
   */
  fog() {
    const device = this.eyes ? this.world.device(this.eyes) : null;
    const sight = this.sight();
    const verdicts = device ? sight.ofDevice(device) : sight.ofSegment(this.watching);
    const covers = [Fog.stripes()];
    for (const castle of this.castles) {
      const verdict = verdicts.get(castle.segment.key);
      covers.push(...this.cover(castle.area(), verdict, castle));
      // A dark network still says which it is: its board is drawn again, above its fog.
      if (!verdict || !['home', 'open'].includes(verdict.state)) {
        covers.push(this.board(castle.place.x, castle.box.y - Castle.PLATE, castle.heading(), castle.segment.colour));
      }
    }
    const pier = this.places.of(this.world.ends.internet);
    const sea = verdicts.get(this.world.ends.internet);
    covers.push(...this.cover({ x: pier.x - 70, y: pier.y - 46, width: 300, height: 92 }, sea, null));
    // The way out still says what it is when it is dark: its words are drawn again, above.
    if (!sea || !['home', 'open'].includes(sea.state)) covers.push(this.pierWords());
    return covers;
  }

  /** One network's cover, by what the onlooker may reach of it. A verdict unknown is dark. */
  cover(area, verdict = { state: 'shut' }, castle) {
    // The fog's words stand under the network, never over its houses: below it, or above it
    // when below there is no more island.
    const middle = (words) => {
      const height = MapPage.boardBox(0, 0, words).height;
      const below = area.y + area.height + 4;
      const y = below + height > Look.FIELD.height - Look.SHORE ? area.y - height - 4 : below;
      return this.board(area.x + area.width / 2, y, words, Look.ROAD_EDGE);
    };
    const covers = {
      home: () => [],
      open: () => [],
      shut: () => [Fog.dark(area, [])],
      ports: () => [Fog.striped(area), middle(say('fog.ports', { ports: verdict.ports.join(', ') }))],
      some: () => [Fog.striped(area), middle(say('fog.some', { who: verdict.members.join(', ') }))],
      hosts: () => {
        const holes = [];
        const signs = [];
        const unseen = [];
        for (const host of verdict.hosts) {
          const row = castle && host.device ? castle.rowOf(host.device) : null;
          if (row) {
            holes.push(row);
            if (host.ports.length) {
              signs.push(this.board(row.x + row.width / 2, row.y + row.height, this.doorLines(host), Look.ROAD_EDGE, true));
            }
          } else {
            const who = host.name ? `${host.name} (${host.ip})` : host.ip;
            unseen.push(host.ports.length ? `${who}: ${host.ports.join(', ')}` : who);
          }
        }
        if (unseen.length) signs.push(middle(say('fog.hosts', { hosts: unseen.join('; ') })));
        return [Fog.dark(area, holes), ...signs];
      },
    };
    return (covers[verdict.state] || covers.shut)();
  }

  /** A machine's doors as the fog's board lists them: one to a line, each with what its note says it is. */
  doorLines(host) {
    return Sight.doors(host.ports).map(({ label, group }) => {
      const gist = Sight.gist(this.note(host.ip, label, group).text);
      return gist ? `${label} — ${gist}` : label;
    }).join('\n');
  }

  titleOf(key) {
    const network = this.world.network(key);
    if (network) return network.title;
    if (key === this.world.ends.internet) return say('end.internet');
    return key === this.world.ends.router ? say('end.router') : key;
  }

  /** The sign a place has in a row: a network the pennant of its castle, the router his picture, and what is outside a signpost's arrow. */
  sign(key) {
    if (key === this.world.ends.router) return this.sprites.icon('router');
    const network = this.world.network(key);
    return network ? Icon.pennant(network.colour) : Icon.of('away');
  }

  /**
   * What is visible on the canvas. Zoom stretches everything together — castles, roads and
   * carts: this is a map, not a page of text, and magnifying half of it would be odd.
   */
  viewBox() {
    const width = Look.FIELD.width / this.zoom;
    const height = Look.FIELD.height / this.zoom;
    const edge = 120;
    const x = Math.max(-edge, Math.min(Look.FIELD.width + edge - width, this.eye.x - width / 2));
    const y = Math.max(-edge, Math.min(Look.FIELD.height + edge - height, this.eye.y - height / 2));
    return `${x.toFixed(1)} ${y.toFixed(1)} ${width.toFixed(1)} ${height.toFixed(1)}`;
  }

  static ZOOMS = { least: 0.6, most: 4 };

  /** Zoom in or out. The point under the cursor stays under the cursor. */
  scale(times, at) {
    const zoom = Math.max(MapPage.ZOOMS.least, Math.min(MapPage.ZOOMS.most, this.zoom * times));
    if (zoom === this.zoom) return;
    if (at && at.clientX !== undefined) {
      const before = Svg.point(this.map, at);
      const box = this.map.getBoundingClientRect();
      const width = Look.FIELD.width / zoom;
      const height = Look.FIELD.height / zoom;
      this.eye = {
        x: before.x - ((at.clientX - box.left) / box.width - 0.5) * width,
        y: before.y - ((at.clientY - box.top) / box.height - 0.5) * height,
      };
    }
    this.zoom = zoom;
    this.told();
    this.draw();
  }

  /** Back to the whole island: zoom at one, the eye in the middle. */
  whole() {
    this.zoom = 1;
    this.eye = { x: Look.FIELD.width / 2, y: Look.FIELD.height / 2 };
    this.told();
    this.draw();
  }

  told() {
    const said = document.getElementById('zoom');
    if (said) said.textContent = `${Math.round(this.zoom * 100)}%`;
  }

  /**
   * A sign by a road steps aside while the pointer is over it, and comes back when it leaves.
   *
   * Signs live in a layer that takes no pointer events at all — a caption must never eat a
   * click meant for the house beneath it — so being "over" one is worked out from coordinates.
   * `:hover` could not do this anyway: hiding a sign would end the hover that hid it, and it
   * would flicker on and off under a still cursor.
   */
  peek(event) {
    if (!this.signs || !this.signs.length) return;
    const at = event ? Svg.point(this.map, event) : null;
    for (const sign of this.signs) {
      const box = sign.dataset;
      const over = Boolean(at) && at.x >= +box.x && at.x <= +box.x + +box.width
        && at.y >= +box.y && at.y <= +box.y + +box.height;
      sign.classList.toggle('away', over);
    }
  }

  /** Where the cursor landed on the field: the menu opens under it, not in a corner. */
  spot(event) {
    const box = this.field.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  }

  /** Everything about a house is done among its details: buttons in one row. Its address is copied by a button of its own, beside the name. */
  tools(device) {
    const row = Rows.node('div', 'tools');
    const put = (label, run, on) => row.append(Rows.button(label, run, on ? 'on' : ''));
    if (this.eyes === device.key) put(say('tool.clear-fog'), () => this.blind());
    else if (!this.beyondOnly(device)) put(say('tool.where-it-may-go'), () => this.showDevice(device));
    put(say(device.pinned ? 'tool.unpin' : 'tool.pin'),
        () => this.remember(device, { pinned: !device.pinned }), device.pinned);
    put(say(device.hidden ? 'tool.unhide' : 'tool.hide'),
        () => this.remember(device, { hidden: !device.hidden }), device.hidden);
    put(say('tool.copy-mac'), () => this.copy(device.key));
    return row;
  }

  castleMenu(castle) {
    const key = castle.segment.key;
    const look = this.look(key);
    return [
      { label: say('menu.rename'), field: { value: castle.segment.title,
                                            run: (title) => this.repaint(key, { title }) } },
      { label: say('menu.colour'), nest: () => this.colours(key) },
      { split: true },
      { label: say(look.folded ? 'menu.unfold' : 'menu.fold'),
        run: () => this.relook(key, { folded: !look.folded }) },
      { label: say('menu.sorting'), nest: () => this.sorts(key) },
      { label: say('menu.columns'), nest: () => this.columns(key) },
    ];
  }

  roadMenu(corridor) {
    const commands = corridor.ways.flatMap((way) => way.road.openings
      .flatMap((opening) => opening.rules.map((rule) => rule.command))).filter(Boolean);
    return [
      { label: say('menu.show-rules'),
        run: () => this.book.tell('roads', corridor.key) },
      { label: say('menu.what-shuts-it'), run: () => this.book.tell('shut', corridor.key) },
      { split: true },
      { label: say('menu.copy-command'),
        run: () => this.copy(commands.length ? commands[0] : '') },
    ];
  }

  townMenu() {
    return [
      { label: say('menu.refresh'), run: () => this.refresh() },
      { label: say('menu.who-reaches-router'), run: () => this.book.tell('router') },
      ...(this.settings ? [{ split: true }, { label: say('menu.who-sees-map'), run: () => this.book.tell('watchers') }] : []),
    ];
  }

  fieldMenu() {
    return [
      { label: say('tool.clear-fog'), on: Boolean(this.eyes || this.watching), run: () => this.blind() },
      { label: say('menu.access-shown-as'), nest: () => this.shows() },
      { label: say('menu.layers'), nest: () => this.layerList() },
      { split: true },
      { label: say('menu.whole-island'), run: () => this.whole() },
      { label: say('menu.lay-out-again'), run: () => this.spread() },
      { label: say('menu.save-picture'), run: () => this.snapshotPng() },
    ];
  }

  /** A set of buttons for a menu nest: colour, sorting, columns, layers, how access is shown. */
  static buttons(items) {
    const box = document.createElement('div');
    box.className = 'kinds';
    for (const item of items) {
      const button = document.createElement('button');
      button.type = 'button';
      button.textContent = item.label;
      if (item.on) button.classList.add('on');
      button.addEventListener('click', item.run);
      box.append(button);
    }
    return box;
  }

  colours(key) {
    const now = (this.world.network(key) || {}).colour;
    return MapPage.buttons(Look.PALETTE.map((colour) => ({
      label: colour === now ? `● ${say('menu.now')}` : '●', on: colour === now,
      run: () => this.repaint(key, { colour }),
    })));
  }

  sorts(key) {
    const look = this.look(key);
    return MapPage.buttons(['as-is', 'name', 'address', 'kind'].map((sort) => ({
      label: say(`sort.${sort}`), on: (look.sort || 'as-is') === sort,
      run: () => this.relook(key, { sort }),
    })));
  }

  columns(key) {
    const look = this.look(key);
    return MapPage.buttons([0, 1, 2, 3, 4].map((columns) => ({
      label: columns ? String(columns) : say('menu.columns-auto'), on: (look.columns || 0) === columns,
      run: () => this.relook(key, { columns }),
    })));
  }

  shows() {
    return MapPage.buttons(Look.SHOWS.map((name) => ({
      label: say(`shown.${name}`), on: this.access === name,
      run: () => {
        this.access = name;
        MapPage.remember('access', name);
        this.draw();
      },
    })));
  }

  layerList() {
    return MapPage.buttons(['roads', 'devices', 'notes', 'carts'].map((key) => ({
      label: say(`layer.${key}`), on: this.layers[key],
      run: () => {
        this.layers[key] = !this.layers[key];
        this.draw();
      },
    })));
  }

  //: How fast a cart rolls, in units of the road a second, and how far behind the one before it a cart of the same castle
  //: sets out: from one spot at once, they would ride one over another as far as the square, and only the top one be seen.
  static SPEED = 90;
  static BEHIND = 90;

  /**
   * Carts from the live connections: where someone walks now, a cart rolls.
   *
   * A cart's way is the road of the castle that calls, a part of the way round the square, past the
   * Guardian, and the road of the one being called.
   */
  harness(corridors) {
    const traffic = (this.world.traffic && this.world.traffic.rows) || [];
    const byKey = new Map(corridors.map((corridor) => [corridor.key, corridor]));
    const town = this.world.ends.router;
    const round = new Round(Plaza.box(this.places.of(town), this.square()));
    //: How many carts have left each castle already.
    const left = new Map();
    for (const row of traffic) {
      // The router is not a castle and has no road of his own. A cart that talks to him rides its
      // own castle's road and stops where it comes out on his square, which is exactly where the
      // conversation goes.
      const from = row.from === town ? null : byKey.get(row.from);
      const to = row.to === town ? null : byKey.get(row.to);
      if ((row.from !== town && !from) || (row.to !== town && !to)) continue;
      if (!from && !to) continue;
      const path = new Track(round.path(from, to)).steps;
      const length = MapPage.walk(path);
      if (!length) continue;
      // As many carts as named riders: each rides for somebody, not for "traffic in general".
      const riders = row.who || [];
      const many = Math.max(1, Math.min(riders.length || 3, row.count > 19 ? 3 : (row.count > 4 ? 2 : 1)));
      for (let number = 0; number < many; number += 1) {
        const rider = riders[number];
        const device = rider && this.world.dweller(rider.ip);
        // A cart's colour is the colour of the castle it left: whose cart is on the road
        // stays visible even when the rider is a stranger and a crate rides instead of a device.
        const ride = new Ride(Gallery.picture(Cart, this.colourOf(row.from), this.aboard(rider, device)));
        const node = Svg.el('g', { class: 'cart' }, ...ride.nodes);
        // The same cart between two draws is the same cart: it is known by its road and its
        // rider, so a redraw does not set a resting cart rolling again.
        const key = `${row.from}>${row.to}#${rider ? rider.ip : number}`;
        const before = left.get(row.from) || 0;
        left.set(row.from, before + 1);
        // A road that ends at the router ends for good: whoever calls the router is talking to
        // him, not through him, and there is nothing beyond the square to draw.
        const cart = { node, ride, key, path, length, unloads: !to,
                       at: ((length / many) * number + before * MapPage.BEHIND) % length };
        this.carts.push(cart);
        MapPage.place(cart);
        if (this.held && this.held.key === key) {
          // The mouse is still on this cart; only the node beneath it is new.
          this.held.node = node;
          node.classList.add('watched');
        }
        node.addEventListener('pointerenter', () => {
          // One cart at a time. While the mouse holds one, the rest of the road is not
          // listening: the caption still belongs to the first, and two carts stopped on the
          // same spot hide one another.
          if (this.held) return;
          this.hint.show(this.aboutCart(row, rider, device));
          this.held = { key, node, since: performance.now() };
          node.classList.add('watched');
          this.map.classList.add('watching');
        });
        node.addEventListener('pointerleave', () => {
          if (!this.held || this.held.key !== key) return;
          this.hint.hide();
          this.touched.set(key, performance.now());
          this.release();
        });
      }
    }
    return this.carts.map((cart) => cart.node);
  }

  /** What stands on a cart: the rider's own picture, the one its house has; a crate for one the map does not know. */
  aboard(rider, device) {
    if (device) return this.sprites.grid(device.kind);
    return rider && this.isRouter(rider.ip) ? this.sprites.grid('router') : Cart.STRANGER;
  }

  /**
   * The colour of whoever set out: a cart wears its castle's colour.
   *
   * From overseas, and from the router, it is plain wood: neither the sea nor the router
   * belongs to a castle, and borrowing a colour would name the wrong owner.
   */
  colourOf(key) {
    const network = this.world.network(key);
    return network ? network.colour : '#d9c08a';
  }

  /** Is this one of the router's own addresses? He is no dweller, and no stranger either. */
  isRouter(ip) {
    return this.world.segments.some((segment) => segment.gateway === ip);
  }

  /**
   * What to tell about a cart: who rides, from where and to where. A stranger is an address.
   *
   * When the road starts at the router's square the rider is the router, and the road has said
   * so already — naming him again would only read as "the router rides the router".
   */
  aboutCart(row, rider, device) {
    const road = `${this.titleOf(row.from)} → ${this.titleOf(row.to)}`;
    const head = !rider || this.isRouter(rider.ip)
      ? say('cart.road', { road, count: row.count })
      : (device ? say('cart.rider', { who: device.name || rider.ip, road, count: rider.count })
        : say('cart.stranger', { ip: rider.ip, road, count: rider.count }));
    const load = this.cargo(row, rider);
    return load.length ? [head, say('cart.carries'), ...load].join('\n') : head;
  }

  //: How many doors a caption names. Beyond that it is a list, not a hint.
  static CARGO = 4;

  /**
   * What the cart is carrying: the doors its rider knocks at on the far end of this road.
   *
   * This is what makes a cart to the router's square readable at all — without it one sees a
   * cart arrive at the router and has no way of telling whether that is the DNS being asked,
   * the map reading the tables, or somebody logging in.
   *
   * The road each walk belongs to comes from the router's own sorting, so the page matches
   * keys and does not go guessing castles from addresses.
   */
  cargo(row, rider) {
    if (!rider) return [];
    return this.trips(rider.ip).filter((trip) => trip.where === row.to)
      .slice(0, MapPage.CARGO).map((trip) => this.walk(trip));
  }

  static walk(points) {
    let length = 0;
    for (let step = 0; step + 1 < points.length; step += 1) {
      length += Math.hypot(points[step + 1].x - points[step].x, points[step + 1].y - points[step].y);
    }
    return length;
  }

  static along(points, distance) {
    let left = distance;
    for (let step = 0; step + 1 < points.length; step += 1) {
      const dx = points[step + 1].x - points[step].x;
      const dy = points[step + 1].y - points[step].y;
      const part = Math.hypot(dx, dy);
      if (left <= part) {
        const share = part ? left / part : 0;
        return { x: points[step].x + dx * share, y: points[step].y + dy * share };
      }
      left -= part;
    }
    return points[points.length - 1];
  }

  //: How long a cart stands at the edge of the square once its road has ended, and how much of
  //: that it spends fading away. Long enough to see it arrive, short enough not to be in the way.
  static UNLOADS = 3000;
  static FADES = 600;
  //: How pale it goes the moment it arrives, and over what stretch of road a fresh one gains
  //: its colour as it rolls out of the castle.
  static PALE = 0.45;
  static SETS_OUT = 40;

  //: How long a cart stands still after the mouse lets it go — long enough to finish the line
  //: one was reading, short enough that the road does not fill up with carts standing about.
  static REST = 10000;
  //: And the longest the mouse may hold one at all. Without this a cart could be held for
  //: good: the pointer leaves the map by a way that sends no word — a window changes, the
  //: page is scrolled away — and the cart stands on the road until it is reloaded.
  static HOLD = 300000;

  /** The mouse lets the cart go: the road starts listening again. */
  release() {
    if (!this.held) return;
    this.held.node.classList.remove('watched');
    this.map.classList.remove('watching');
    this.held = null;
  }

  /** And lets go by itself of one it never left. */
  unhand(now) {
    if (this.held && now - this.held.since >= MapPage.HOLD) this.release();
  }

  /**
   * A cart stands still while the mouse is on it, and for ten seconds after it leaves.
   *
   * Otherwise the caption cannot be read: by the first line the cart has rolled out from
   * under the cursor, the hint goes dark, and one is left chasing it down the road.
   */
  resting(cart, now) {
    // One that has begun to fade at the gate is past holding: stopping it there would leave a
    // ghost standing on the road for the whole ten seconds.
    if (cart.waits !== undefined && cart.waits <= MapPage.FADES) return false;
    if (this.held && this.held.key === cart.key) return true;
    const left = this.touched.get(cart.key);
    return left !== undefined && now - left < MapPage.REST;
  }

  /**
   * One cart, one frame.
   *
   * A cart whose road ends at the router's square has nowhere to go on: it arrives, stands pale
   * at its edge while the goods change hands, fades out, and another sets out from the castle.
   * Before, it winked out at the gate and was back at its castle in the same frame, which read
   * as the map losing carts rather than as a journey that ends there.
   */
  nudge(cart, now, step) {
    if (this.resting(cart, now)) return;
    if (cart.waits !== undefined) {
      // The wait runs down only while nobody holds the cart: its caption is still being read.
      cart.waits -= step;
      if (cart.waits <= 0) {
        cart.waits = undefined;
        cart.at = 0;
      }
      return;
    }
    cart.at += (MapPage.SPEED * step) / 1000;
    if (cart.at < cart.length) return;
    if (!cart.unloads) {
      cart.at %= cart.length;
    } else {
      cart.at = cart.length;
      cart.waits = MapPage.UNLOADS;
    }
  }

  /**
   * How solid a cart looks: it gains its colour leaving the castle, and at the router's square it
   * stands pale and then fades away altogether. One that rides through keeps its colour: it is
   * only the end of a road that is worth showing as an end.
   */
  static paleness(cart) {
    if (cart.waits !== undefined) return MapPage.PALE * Math.min(1, cart.waits / MapPage.FADES);
    if (!cart.unloads) return 1;
    return Math.min(1, cart.at / MapPage.SETS_OUT);
  }

  roll() {
    const now = performance.now();
    const step = Math.min(80, now - (this.rolled || now));
    this.rolled = now;
    this.unhand(now);
    for (const cart of this.carts) {
      this.nudge(cart, now, step);
      MapPage.place(cart);
      const pale = MapPage.paleness(cart);
      if (pale !== cart.pale) {
        cart.pale = pale;
        cart.node.setAttribute('opacity', pale.toFixed(2));
      }
    }
    this.queue();
    this.watch(now);
    if (this.carts.length) this.rolling = requestAnimationFrame(() => this.roll());
  }

  //: How far ahead a cart looks to know which way it is turning, in units of the road.
  static AHEAD = 6;

  /**
   * Puts a cart where it is on its way, turned the way it goes. Where that is, is kept on the cart: the
   * Guardian's eye needs it too, and working it out a second time would be the same answer at twice the price.
   */
  static place(cart) {
    const spot = MapPage.along(cart.path, cart.at);
    const next = MapPage.along(cart.path, cart.at + MapPage.AHEAD);
    cart.spot = spot;
    cart.node.setAttribute('transform', `translate(${spot.x - Ride.ROAD.x} ${spot.y - Ride.ROAD.y})`);
    cart.ride.turn(next.x - spot.x, next.y - spot.y, cart.at);
  }

  /**
   * The nearer cart over the farther: the lower on the map, the nearer. One pass a frame, and in a few
   * frames the row puts itself in order. The cart under the mouse never leaves its place in the page:
   * moved, it would tell the page that the mouse has left it.
   */
  queue() {
    for (let order = 1; order < this.carts.length; order += 1) {
      const [far, near] = [this.carts[order - 1], this.carts[order]];
      if (far.spot.y <= near.spot.y) continue;
      if (this.held && this.held.key === near.key) near.node.after(far.node);
      else far.node.before(near.node);
      [this.carts[order - 1], this.carts[order]] = [near, far];
    }
  }

  /**
   * One device, several yards: point at it in one and it lights up in all of them.
   *
   * That is the whole of "these are the same device" said without a word, and it has to be
   * said — two identical houses in two yards read as two devices otherwise.
   */
  together(key, lit) {
    for (const node of this.map.querySelectorAll(`[data-device="${CSS.escape(key)}"]`)) {
      node.classList.toggle('lit', lit);
    }
  }

  /** Pinned houses are drawn over the fog: they are the ones being watched. */
  pinned() {
    const kept = this.world.devices.filter((device) => device.pinned && !device.hidden);
    if (!kept.length) return [];
    const group = Svg.el('g');
    for (const castle of this.castles) {
      const mine = kept.filter((device) => this.livesIn(device, castle.segment.key));
      if (!mine.length) continue;
      const seen = new Castle(castle.segment, mine, castle.place, { ...castle.look, folded: false });
      seen.devices = mine;
      group.append(seen.houses(this));
    }
    return [group];
  }

  static LINE = 19;
  static MOST = 34;
  /** The longest line of a board that lists, a door and what it is: "udp 19134 — " and a note's gist. */
  static LIST = 60;

  /** A long caption is cut between words: two lines beat an ellipsis. */
  static wrap(words, most = MapPage.MOST) {
    const lines = [];
    // A line break the words carry is kept: a list of doors is a list, one to a line.
    for (const paragraph of String(words).split('\n')) {
      let line = '';
      for (const word of paragraph.split(' ')) {
        if (line && `${line} ${word}`.length > most) {
          lines.push(line);
          line = word;
        } else {
          line = line ? `${line} ${word}` : word;
        }
      }
      if (line) lines.push(line);
    }
    return lines;
  }

  /** Where a board with these words stands: the board and whatever must cover it measure alike. */
  static boardBox(x, y, words, most = MapPage.MOST) {
    const lines = MapPage.wrap(words, most);
    const width = Math.max(...lines.map((line) => line.length)) * 8.6 + 22;
    const height = lines.length * MapPage.LINE + 8;
    // A sign does not drift off the island's edge: it still has to be read.
    const middle = Math.max(width / 2 + 10, Math.min(Look.FIELD.width - width / 2 - 10, x));
    return { x: middle - width / 2, y, width, height, middle, lines };
  }

  /**
   * A board of words. `list`: lines that start at the board's left edge and may run longer — a list of doors
   * reads down its left side; other boards are a few words, centred.
   */
  board(x, y, words, colour, list = false) {
    const box = MapPage.boardBox(x, y, words, list ? MapPage.LIST : MapPage.MOST);
    const start = (order) => (list
      ? Svg.words(box.x + 11, y + 13 + order * MapPage.LINE, box.lines[order], { fill: Look.INK, 'font-size': 15, 'text-anchor': 'start' })
      : Svg.words(box.middle, y + 13 + order * MapPage.LINE, box.lines[order], { fill: Look.INK, 'font-size': 15 }));
    // The board remembers its own box. A sign by a road hides when the pointer comes over it,
    // and that is worked out from these numbers rather than from getBBox on every mouse move.
    return Svg.el('g', { class: 'sign', 'data-x': box.x, 'data-y': y,
                         'data-width': box.width, 'data-height': box.height },
      Svg.el('rect', { x: box.x, y, width: box.width, height: box.height, fill: Look.BOARD,
                       stroke: colour, 'stroke-width': 3, rx: 3 }),
      ...box.lines.map((_, order) => start(order)));
  }

  // --- what the map says -------------------------------------------------------------------------
  aboutCastleRoads(corridor) {
    // Each direction on its own line: on one line this cannot be read at all.
    const rows = corridor.ways.map((way) => {
      const road = way.road;
      const where = say(way.way === 'out' ? 'road.to' : 'road.from',
                        { title: this.titleOf(way.way === 'out' ? road.target : road.source) });
      const only = road.only ? ` (${say('road.only', { name: road.only })})` : '';
      const why = road.byDefault ? `, ${say('road.no-rule')}` : '';
      const moss = road.dead ? `, ${say('road.never-used')}` : '';
      return `${where}: ${say(`road.width.${road.width}`)}${only}${why}${moss}`;
    });
    return [say('road.of', { title: corridor.title }), ...rows].join('\n');
  }

  aboutDevice(device) {
    const where = device.seats.map((seat) => `${seat.ip} — ${this.titleOf(seat.segment)}`).join('\n');
    const kind = device.kind ? say(`kind.${device.kind}`) : '';
    return [(device.name || say('device.nameless'))
              + (device.online ? '' : ` — ${say('device.offline')}`), kind, where]
      .filter(Boolean).join('\n');
  }

  /** The pier says what it is and where the rest is told: each network's own lines of access. */
  aboutSea() {
    return [say('pier.head'), say('pier.see-access')].join('\n');
  }

  tellSea() {
    this.details.show({ face: Portrait.sign('away'), title: say('pier.head'), parts: [Rows.words(say('pier.see-access'))] });
  }

  /**
   * A click on a house is "through its eyes": the fog at once, the list of roads at once.
   * That is what a map leads one to expect: poke a dweller and see where it goes.
   */
  showDevice(device) {
    // A dweller of the yard beyond the gate has no eyes the map could lend: what it may reach is
    // decided by a router that is not ours.
    this.eyes = this.beyondOnly(device) ? '' : device.key;
    this.watching = '';
    // A knock that failed has told nothing, so a click makes it again.
    const door = MapPage.door(device);
    if ((this.doors.get(door) || {}).error) this.doors.delete(door);
    this.draw();
    this.book.tell('device', device.key);
  }

  /** Whether a device lives only in the yard beyond the gate. */
  beyondOnly(device) {
    const outside = new Set(this.world.segments.filter((one) => one.outside).map((one) => one.key));
    return device.homes.length > 0 && device.homes.every((home) => outside.has(home));
  }

  /**
   * A click on a subnet's heading or its walls is the same, through the eyes of the whole
   * subnet: what none of its devices may reach goes dark, and its road signs come out.
   */
  showSegment(key) {
    // The yard beyond the gate is looked at, not looked through: its rules are not ours.
    this.watching = this.world.network(key).outside ? '' : key;
    this.eyes = '';
    this.draw();
    this.book.tell('castle', key);
  }

  // --- what the book tells of, by its key: see Book.TALES ----------------------------------------
  /** A dweller's details and a knock at once: a click means "show all you know". */
  tellDevice(key) {
    const device = this.world.device(key);
    if (!device) return false;
    this.knock(device);
    this.details.device(device, this.eyes === key ? this.reach(device) : null);
    return true;
  }

  /** A network's details. One that shows as a tunnel has no castle, and is told of all the same. */
  tellCastle(key) {
    const segment = this.world.network(key);
    if (!segment) return false;
    const folk = this.world.devices.filter((device) => this.livesIn(device, key));
    this.details.castle(segment, folk, this.gateNotes(key), segment.outside ? [] : this.reachOf({ segment: key }));
    return true;
  }

  tellRoads(key) {
    const lane = this.lanes.find((one) => one.key === key);
    if (!lane) return false;
    this.details.roads(lane, this.gateNotes(key));
    return true;
  }

  /** What shuts the roads of one castle. It may have none left on the map: what shuts them all is then the whole story. */
  tellShut(key) {
    if (!this.world.network(key) && key !== this.world.ends.internet) return false;
    this.details.shut(this.titleOf(key), this.world.roads.filter((road) => [road.source, road.target].includes(key) && road.shutBy.length));
    return true;
  }

  tellFound(asked) {
    this.details.found(this.sought(asked));
  }

  /** Who sees the map is told only to one who may change it. */
  tellWatchers() {
    if (!this.settings) return false;
    this.details.watchers();
    return true;
  }

  /** Where one address walks right now. Only our own dwellers are counted this way. */
  trips(ip) {
    return ((this.world.traffic && this.world.traffic.trips) || {})[ip] || [];
  }

  /** One walk in words: to whom, at which door, and how many at once. */
  walk(trip) {
    const port = trip.port ? `:${trip.port}` : '';
    // The protocol is named only when it is not tcp: otherwise one address over tcp and
    // over udp looks like a twin line, and it is unclear why there are two.
    const how = trip.protocol && trip.protocol !== 'tcp' ? ` ${trip.protocol}` : '';
    // What the door is the server has said already, in the page's language.
    const about = trip.about ? ` — ${trip.about}` : '';
    const many = trip.count > 1 ? say('walk.count', { count: trip.count }) : '';
    return `${this.whose(trip)}${port}${how}${about}${many}`;
  }

  /**
   * Who is at the far end of a walk and how that is known, best answer first — and nothing is
   * looked up here, all four were in the snapshot already.
   *
   * A dweller is named by the map. Beyond the sea, a house known by name beats the name it
   * was read from — "YouTube" is the answer, `rr2.sn-h5bupjvh-ucnr.googlevideo.com` is only
   * where the answer came from. A bare name beats a house guessed from the address, because
   * the name is a fact and the block is a guess; and the guess, when it is all there is, says
   * plainly that it is one.
   *
   * A remembered name sits between the two. The router gave it to this very address, which
   * the block never did; but he gave it before, and the address may have moved on since. So
   * it outranks the block and still says where it came from.
   */
  farEnd(trip) {
    const known = this.world.dweller(trip.to);
    if (known && known.name) return { who: known.name, by: 'map' };
    if (trip.house && trip.by === 'name') return { who: trip.house, by: 'name' };
    if (trip.remembered) return { who: trip.by === 'memory' ? trip.house : trip.name, by: 'memory' };
    if (trip.name) return { who: trip.name, by: 'name' };
    if (trip.house) return { who: trip.house, by: 'block' };
    return { who: trip.to, by: '' };
  }

  /** The same in words, with the address: a name from memory, or a guess, says that it is one. */
  whose(trip) {
    const { who, by } = this.farEnd(trip);
    if (by === 'memory') return say('walk.remembered', { who, ip: trip.to });
    if (by === 'block') return say('walk.somewhere-in', { who, ip: trip.to });
    return by ? `${who} (${trip.to})` : who;
  }

  /** What the doors are known by: a device at an address. The same one at another address has yet to be knocked at. */
  static door(device) {
    const seat = Details.seat(device);
    return `${device.key} ${seat ? seat.ip : ''}`;
  }

  /**
   * Knock at a dweller's doors. A knock is a deed in the network: it is made once, however often the house is clicked or its
   * leaf told anew, and again only by the button. Beyond the gate is not our network, and in an old snapshot an address may
   * have been another's than it is now: there nobody knocks.
   */
  async knock(device, again = false) {
    const seat = Details.seat(device);
    const door = MapPage.door(device);
    if (!seat || this.world.past || this.beyondOnly(device) || (this.doors.has(door) && !again)) return;
    const known = (what) => {
      this.doors.set(door, what);
      // By the time of the answer the leaf may be another's, and the device may be at another address.
      if (this.book.tells('device', device.key)) this.details.doors(this.world.device(device.key));
    };
    known({ waits: true });
    let answer;
    try {
      answer = await Api.request('POST', '/api/ports', { ip: seat.ip });
    } catch (err) {
      answer = { error: err.message };
    }
    known(answer);
  }

  /**
   * Everywhere a device may and may not go: three answers, because one list answers badly.
   *
   * "Where it may go" alone leaves the reader counting subnets on their fingers to work out
   * what is missing, and that is the half people actually came to check. And a road that
   * leads to one named house is not a way into that subnet at all — it is a way to that one
   * house — so it stands apart rather than reading as "this subnet is open".
   *
   * "Only the router" on the road to the router itself is no exception, and no news either.
   */
  reach(device) {
    return this.reachOf({ device });
  }

  /**
   * Where a device, or a whole subnet, may go, line by line: the internet first, then the
   * networks by their numbers. A line is a mark and the place, and its exceptions; the networks
   * are judged as the fog judges them, by web/sight.js.
   *
   * The router has no line of its own: its address in the onlooker's network is one of that
   * network's addresses, so it stands inside that network's line — as an exception, when it is
   * not as open as the rest of the network. A device on no network the map knows keeps the
   * router on a line of its own.
   */
  reachOf({ device = null, segment = '' }) {
    const homes = device ? device.homes : [segment];
    const sight = this.sight();
    const verdicts = device ? sight.ofDevice(device) : sight.ofSegment(segment);
    const { internet, router } = this.world.ends;
    const line = (key, at) => this.reachLine(key === router ? null : verdicts.get(key), this.way(sight, key, device, segment),
                                             this.closers(key, device, segment), this.placeOf(key, at), key === router ? 'router' : undefined);
    const number = (one) => (Sight.range(one.network) || [Infinity])[0];
    const networks = [...this.world.segments].sort((a, b) => number(a) - number(b));
    const lines = networks.map((one) => {
      const own = line(one.key, homes);
      if (!homes.includes(one.key)) return own;
      const gate = line(router, [one.key]);
      if (gate.mark === 'open') return own;
      return { ...own, mark: own.mark === 'home' ? 'home-most' : own.mark, but: [...(own.but || []), gate] };
    });
    const housed = networks.some((one) => homes.includes(one.key));
    return [line(internet, homes), ...(housed ? [] : [line(router, homes)]), ...lines];
  }

  /** The rules that shut the way toward a place, as the mark of its line names them. */
  closers(target, device, segment) {
    const homes = new Set(device ? device.homes : [segment]);
    return this.ruleNames(this.world.roads.filter((road) => homes.has(road.source) && road.target === target)
      .flatMap((road) => road.shutBy || []));
  }

  /**
   * Rules by their names, as the router keeps them: «between networks, everything else — no»
   * says why a network is dark. One name for several rules is said once, with how many there
   * are. Nothing when there are no rules.
   */
  ruleNames(rules) {
    const seen = new Set();
    const names = new Map();
    for (const rule of rules) {
      if (seen.has(rule.id)) continue;
      seen.add(rule.id);
      const name = rule.comment ? `«${rule.comment}»` : say('rule.nameless', { id: rule.id });
      names.set(name, (names.get(name) || 0) + 1);
    }
    if (!seen.size) return '';
    const list = [...names].map(([name, count]) => (count > 1 ? `${name} ×${count}` : name)).join(', ');
    return say(seen.size > 1 ? 'reach.rules' : 'reach.rule', { rules: list });
  }

  /**
   * A place as a line of access names it, by its name and its addresses: a network's ("192.168.10.x"),
   * the router's in the onlooker's own networks; the internet has none. `title` is the two in one, for
   * a place that is named among another's exceptions.
   */
  placeOf(key, homes) {
    const network = this.world.network(key);
    const gates = key === this.world.ends.router ? homes.map((home) => (this.world.network(home) || {}).gateway).filter(Boolean) : [];
    const [name, address] = [this.titleOf(key), network ? Castle.shortNet(network.network) : [...new Set(gates)].join(', ')];
    return { key, name, address, title: address ? `${address} / ${name}` : name };
  }

  /**
   * The road toward a place as the onlooker travels it: its width, the ports of the openings
   * that are the onlooker's, and what a "most" leaves out, piece by piece with the rules that
   * shut each. None when there is no such road.
   */
  way(sight, target, device, segment) {
    let found;
    if (device) {
      found = sight.deviceRoads(device).find(({ road }) => road.target === target);
    } else {
      const road = this.world.roads.find((one) => one.source === segment && one.target === target && one.width !== 'shut');
      const home = this.world.network(segment);
      const range = home ? Sight.range(home.network) : null;
      const everyone = road ? road.openings.filter((opening) => !range || Sight.covers(opening.from, range[0], range[1])) : [];
      found = everyone.length ? { road, openings: everyone } : null;
    }
    if (!found) return null;
    return { width: found.road.width, shut: found.road.shutParts || [],
             ports: Sight.byPort([...new Set(found.openings.map((opening) => sight.label(opening)))]) };
  }

  /**
   * A place's line of access, and its exceptions: of a place open but for some addresses, those
   * addresses, shut; of a place shut but for some addresses or ports, those, open — each an
   * address, or an address and a port, with the machine's name when the map knows it; of a
   * network open only for some devices of the subnet, those devices. The verdict is the
   * network's, or for the router itself the road's width; `place` is what placeOf() says of it.
   *
   * A line of an address, or of an address and a port, carries what a human wrote down about
   * it: what sits there and why it is open. `spot` is what such a note is kept under — the
   * router's lines are "router" in every network, whichever of its addresses they show.
   */
  reachLine(verdict, way, closers, place, spot = place.address) {
    const where = place.address;
    const pieces = way && way.width === 'most'
      ? way.shut.map((piece) => ({ title: piece.where, mark: 'shut', rules: this.ruleNames(piece.by) })) : [];
    const open = () => (pieces.length ? { ...place, mark: 'most', but: pieces } : { ...place, mark: 'open' });
    const shut = () => ({ ...place, mark: 'shut', rules: closers });
    const only = (but) => ({ ...place, mark: 'only', rules: closers, but });
    const at = (address, port, name) => `${[address, port].filter(Boolean).join(' ')}${name ? ` / ${name}` : ''}`;
    const ports = (labels, address, name, kept = address) => Sight.doors(labels).map(({ label, group }) => ({
      title: at(address, label, name), mark: 'port', note: this.note(kept, label, group) }));
    // What a reach opens of the network, line by line: the whole of it, ports of it, machines in it.
    const opened = (reach) => ({
      open: () => [{ title: where, mark: 'open', note: this.note(spot) }],
      ports: () => ports(reach.ports, where, '', spot),
      hosts: () => reach.hosts.flatMap((host) => (host.ports.length ? ports(host.ports, host.ip, host.name)
        : [{ title: at(host.ip, '', host.name), mark: 'open', note: this.note(host.ip) }])),
    }[reach.state] || (() => []))();
    // A few devices of the subnet have their own: each under its name.
    const theirs = (verdict && verdict.others || []).map((one) => ({
      label: `${say('reach.for-whom', { who: one.name })}:`, lines: opened(one.verdict) }));
    if (!verdict) {
      if (!way || way.width === 'shut') return shut();
      return way.width === 'ports' ? only(ports(way.ports, where, '', spot)) : open();
    }
    const lines = {
      home: () => ({ ...place, mark: 'home' }),
      open,
      ports: () => only([...opened(verdict), ...theirs]),
      hosts: () => only([...opened(verdict), ...theirs]),
      some: () => only(theirs),
      shut,
    };
    return (lines[verdict.state] || shut)();
  }

  /**
   * What a human wrote down about a line of access, "Vaultwarden" or "DNS of the router": the key
   * it is kept under — the place, and the protocol and ports when there are any — the words, and
   * a way to change them when the map may be changed from here. None for a line with no place.
   */
  note(spot, label = '', group = label) {
    if (!spot) return null;
    const key = [spot, label].filter(Boolean).join(' ');
    const notes = this.world.ports || {};
    // A door's own note first; else the note written for the whole label it came in — "tcp 25565-25567" — which
    // says what each of its doors is until one has its own. A note saved here is the door's own.
    const whole = [spot, group].filter(Boolean).join(' ');
    return { key, text: notes[key] || notes[whole] || '',
             save: this.world.move.allowed ? (text) => this.notePort(key, text) : null };
  }

  /**
   * Writes down what a line of access is for; an empty note takes it away. The words as the map
   * kept them, or null when it did not keep them — the reason is said above the page.
   */
  async notePort(key, text) {
    let answer;
    try {
      answer = await Api.request('PUT', '/api/port', { key, note: text });
    } catch (err) {
      this.warn(say('save.failed', { why: err.message }));
      return null;
    }
    this.warn('');
    const ports = { ...(this.world.ports || {}) };
    if (answer.note) ports[answer.key] = answer.note;
    else delete ports[answer.key];
    this.world.ports = ports;
    return answer.note;
  }

  /** A device's name: the router does not know it, a human does. */
  naming(device) {
    const row = document.createElement('div');
    row.className = 'naming';
    const field = document.createElement('input');
    field.type = 'text';
    field.name = 'name';
    field.defaultValue = device.name || '';
    field.maxLength = 48;
    field.placeholder = say('device.name.hint');
    const save = document.createElement('button');
    save.type = 'button';
    save.textContent = say('save');
    const send = () => {
      field.value = field.value.trim();
      this.remember(device, { name: field.value });
    };
    save.addEventListener('click', send);
    field.addEventListener('keydown', (event) => { if (event.key === 'Enter') send(); });
    row.append(field, save);
    return row;
  }

  // --- who sees the map ----------------------------------------------------------------------------
  /** A setting the server keeps. It is asked for only where it may be changed; not known, it is not shown. */
  async learnSettings() {
    let why = this.forbidden();
    try {
      this.settings = why ? null : await Api.request('GET', '/api/settings');
    } catch (err) {
      this.settings = null;
      why = err.message;
    }
    this.book.write();
    if (!this.book.tells('watchers')) return;
    this.book.retell();
    // Whoever had the list open is told why it was put away: the snapshot has nothing to do with it.
    if (why) this.warn(why);
  }

  /** The networks the map can be shown to, and whether it is. The one beyond the gate is not ours. */
  watched() {
    const shown = new Set(this.settings ? this.settings.show : []);
    return this.world.segments.filter((segment) => !segment.outside).map((segment) => ({ segment, sees: shown.has(segment.network) }));
  }

  async showTo(show) {
    try {
      this.settings = await Api.request('PUT', '/api/settings', { show });
    } catch (err) {
      this.warn(err.message);
      return;
    }
    this.warn('');
    this.book.write();
  }

  // --- deeds from the menu -----------------------------------------------------------------------
  look(key) {
    return (this.places && this.places.looks[key]) || {};
  }

  async relook(key, fields) {
    this.places.looks[key] = { ...this.look(key), ...fields };
    this.draw();
    await this.keepLayout();
  }

  async repaint(key, fields) {
    try {
      await Api.request('PUT', '/api/segment', { segment: key, ...fields });
    } catch (err) {
      this.warn(say('save.failed', { why: err.message }));
      return;
    }
    await this.load();
  }

  async copy(text) {
    if (!text) {
      this.warn(say('copy.nothing'));
      return;
    }
    const lines = text.split('\n').length;
    const short = text.length > 60 ? `${text.slice(0, 57)}…` : text;
    try {
      await navigator.clipboard.writeText(text);
      this.warn(lines > 1 ? say('copy.done.lines', { lines: Count.of(lines, 'line'), text: short }) : say('copy.done', { text: short }));
    } catch (err) {
      this.warn(say('copy.failed', { text }));
    }
  }

  /** The fog lifts, and what lies open in the book is told without it. */
  blind() {
    this.eyes = '';
    this.watching = '';
    this.draw();
    this.book.retell();
  }

  //: A shift smaller than this is a click, not a drag: finger and mouse always tremble a little.
  static STILL = 3;

  stayed(panning) {
    return Math.abs(this.eye.x - panning.eye.x) < MapPage.STILL
      && Math.abs(this.eye.y - panning.eye.y) < MapPage.STILL;
  }

  /** The choice is dropped, by a click on the grass, by the cross of a leaf, by Escape: the fog lifts and the journal lies open again. */
  forget() {
    const chosen = this.eyes || this.watching || this.asked;
    Object.assign(this, { eyes: '', watching: '', asked: '' });
    document.getElementById('seek').value = '';
    if (chosen) this.draw();
    this.book.idle();
  }

  /** Lay out again: the layout is wiped, and the map works the places out for itself. */
  async spread() {
    this.places.places = {};
    this.draw();
    await this.keepLayout();
  }

  async keepLayout() {
    try {
      await Api.request('PUT', '/api/layout', this.places.payload());
      this.warn('');
    } catch (err) {
      this.warn(say('layout.not-saved', { why: err.message }));
    }
  }

  /** The map as a picture: what is on the screen, only as a file. */
  async snapshotPng() {
    const copy = this.map.cloneNode(true);
    copy.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
    const text = new XMLSerializer().serializeToString(copy);
    const image = new Image();
    image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`;
    try {
      await image.decode();
    } catch (err) {
      this.warn(say('picture.failed'));
      return;
    }
    const canvas = document.createElement('canvas');
    canvas.width = Look.FIELD.width * 2;
    canvas.height = Look.FIELD.height * 2;
    canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height);
    const link = document.createElement('a');
    link.download = `${say('picture.file')}-${this.world.taken.slice(0, 16).replace(':', '-')}.png`;
    link.href = canvas.toDataURL('image/png');
    link.click();
  }

  // --- search, hot keys, the shelf of snapshots ---------------------------------------------------
  /** Search by name, address and MAC: the houses found are framed in gold, and listed in the book. */
  seek(text) {
    if (!this.world) return;
    this.asked = text.trim().toLowerCase();
    if (!this.asked) {
      this.forget();
      return;
    }
    this.draw();
    this.book.tell('found', this.asked);
  }

  sought(asked) {
    return this.world.devices.filter((device) => asked && [device.name, device.key, device.kind, ...device.seats.map((seat) => seat.ip)]
      .join(' ').toLowerCase().includes(asked));
  }

  keys(event) {
    if (event.target.tagName === 'INPUT') {
      if (event.key === 'Escape') event.target.blur();
      return;
    }
    if (event.key === 'Escape') { this.menu.hide(); this.forget(); }
    // The Cyrillic letters sit on the same keys: a hot key should not depend on the layout.
    if (event.key === 'r' || event.key === 'к') this.refresh();
    if (event.key === 'f' || event.key === 'а') {
      event.preventDefault();
      document.getElementById('seek').focus();
    }
    if (event.key === '+' || event.key === '=') this.scale(1.2);
    if (event.key === '-') this.scale(1 / 1.2);
    if (event.key === '0') this.whole();
    const number = Number(event.key);
    if (number >= 1 && number <= Look.SHOWS.length) {
      this.access = Look.SHOWS[number - 1];
      MapPage.remember('access', this.access);
      this.draw();
    }
  }

  /** The shelf of snapshots: one may look at how yesterday was. */
  async shelf() {
    const select = document.getElementById('shelf');
    let kept = [];
    try {
      kept = (await Api.request('GET', '/api/history')).kept;
    } catch (err) {
      kept = [];
    }
    const option = (value, textContent) => Object.assign(document.createElement('option'), { value, textContent });
    // The freshest on the shelf is the one the map stands on now, so it is not offered twice.
    const [now, ...past] = kept.length ? kept : [this.world];
    select.replaceChildren(option('', say('bar.now', { time: Page.clock(now.taken) })),
                           ...past.map((one) => option(one.name, Page.moment(one.taken))));
    select.value = this.at;
    select.hidden = kept.length < 2;
    this.tellTime();
  }

  /**
   * When the picture was taken; nothing while there is none. With snapshots to choose from the shelf says it itself; that one
   * looks back is said either way.
   */
  tellTime() {
    const { taken, past } = this.world || {};
    this.when([taken && document.getElementById('shelf').hidden && say('bar.taken', { time: Page.clock(taken) }),
               past && say('bar.looking-back')].filter(Boolean).join(' · '));
  }

  // --- things are moved with a mouse -------------------------------------------------------------
  watchPointer() {
    this.map.addEventListener('pointermove', (event) => this.peek(event));
    this.map.addEventListener('pointerleave', () => this.peek(null));
    this.map.addEventListener('pointerdown', (event) => {
      const grip = event.target.closest('[data-grip]');
      if (grip && event.button === 0) {
        this.sizing = { from: Svg.point(this.map, event), was: { ...Look.FIELD } };
        this.map.setPointerCapture(event.pointerId);
        event.preventDefault();
        return;
      }
      const held = event.target.closest('[data-move]');
      // Grab a place and pull: on empty grass with the left button, with the middle even by a
      // castle. A house, a road, a cart and a castle's yard are not grass: they are clicked,
      // and a click must not be eaten.
      const busy = event.target.closest('[data-move],[data-grip],.house,.lane,.cart,.castle');
      if (event.button === 1 || (!busy && event.button === 0)) {
        this.panning = { from: Svg.point(this.map, event), eye: { ...this.eye } };
        this.map.classList.add('held');
        this.map.setPointerCapture(event.pointerId);
        event.preventDefault();
        return;
      }
      if (!held || event.button !== 0) return;
      const here = Svg.point(this.map, event);
      const place = this.places.of(held.dataset.move);
      // The pointer is captured not here but once the mouse has actually moved. Capturing
      // also redirects the click — it would land on the map's root, and the castle would
      // never see it.
      this.dragging = { name: held.dataset.move, dx: place.x - here.x, dy: place.y - here.y, caught: false };
      this.hint.hide();
      event.preventDefault();
    });
    this.map.addEventListener('pointermove', (event) => {
      if (this.sizing) {
        const here = Svg.point(this.map, event);
        const island = Look.ISLAND;
        Look.FIELD = {
          width: Math.round(Math.max(island.least.width, Math.min(island.most.width,
            this.sizing.was.width + (here.x - this.sizing.from.x)))),
          height: Math.round(Math.max(island.least.height, Math.min(island.most.height,
            this.sizing.was.height + (here.y - this.sizing.from.y)))),
        };
        this.eye = { x: Look.FIELD.width / 2, y: Look.FIELD.height / 2 };
        if (!this.drawing) this.drawing = requestAnimationFrame(() => { this.drawing = null; this.draw(); });
        return;
      }
      if (this.panning) {
        const box = this.map.getBoundingClientRect();
        const view = this.map.viewBox.baseVal;
        const here = {
          x: view.x + (event.clientX - box.left) * (view.width / box.width),
          y: view.y + (event.clientY - box.top) * (view.height / box.height),
        };
        this.eye = { x: this.panning.eye.x + (this.panning.from.x - here.x),
                     y: this.panning.eye.y + (this.panning.from.y - here.y) };
        this.map.setAttribute('viewBox', this.viewBox());
        return;
      }
      if (!this.dragging) return;
      if (!this.dragging.caught) {
        this.map.setPointerCapture(event.pointerId);
        this.dragging.caught = true;
      }
      const here = Svg.point(this.map, event);
      this.places.put(this.dragging.name, here.x + this.dragging.dx, here.y + this.dragging.dy);
      if (!this.drawing) this.drawing = requestAnimationFrame(() => { this.drawing = null; this.draw(); });
    });
    const drop = () => {
      // Dragging the island and poking the grass are the same movement in pixels. A poke
      // means the chosen dweller is let go, and the journal lies open again.
      if (this.panning && this.stayed(this.panning)) this.forget();
      this.panning = null;
      this.map.classList.remove('held');
      if (this.sizing) {
        this.sizing = null;
        this.save();
      }
      if (!this.dragging) return;
      const moved = this.dragging.caught;
      this.dragging = null;
      if (moved) this.save();   // nothing moved, so there is nothing to save
    };
    this.map.addEventListener('pointerup', drop);
    this.map.addEventListener('pointercancel', drop);
  }

  save() {
    clearTimeout(this.saving);
    this.saving = setTimeout(async () => {
      try {
        await Api.request('PUT', '/api/layout', this.places.payload());
        this.warn('');
      } catch (err) {
        this.warn(say('layout.not-saved', { why: err.message }));
      }
    }, 400);
  }

  /**
   * Refresh: the router's snapshot and the NAS's containers, taken anew — the very call any
   * reader can make, POST /api/refresh, which answers once both are written. When one of them
   * could not be taken, the other may well have been: the map is drawn afresh either way, and
   * the reason stays in the line of trouble.
   */
  async refresh() {
    const button = document.getElementById('refresh');
    button.disabled = true;
    this.warn(say('refresh.asking'));
    let trouble = '';
    try {
      await Api.request('POST', '/api/refresh', {});
    } catch (err) {
      trouble = err.message;
    }
    try {
      await this.load();
    } finally {
      button.disabled = false;
    }
    if (trouble) this.warn(trouble);
  }
}

// Words first: nothing may be drawn before the page knows the language it speaks.
Tongue.start().then(() => new MapPage().start());
