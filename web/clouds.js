'use strict';

/*
 * The clouds over what the onlooker may not reach.
 *
 * In the yard of a shut network lies a heap of them, behind the front wall and the gate: the names are hidden, the castle is
 * not. Where only some of the machines are reached, small clouds lie over the houses of the rest. Where the whole network is
 * reached, but not by every door or not by everyone, there is only a mist at the walls, and it hides no name.
 *
 * What may be reached is worked out in web/sight.js, and the boards over the clouds are the map's own: MapPage.overcast().
 */

/** Cumulus clouds on one canvas, the nearer over the farther. A cloud is a few round puffs on a level floor. */
class Cumulus {
  //: The outline over the ground, and the one over a cloud behind.
  static EDGE = '#6478b0';
  static RIM = '#a3b5de';
  //: The tones of a cloud from the shadow to the glint, and after them the curl where one puff lies on another.
  static TONES = ['#a9bbe4', '#c9d6f1', '#e8eefb', '#ffffff', '#d3def4'];
  static CURL = 4;
  //: The shapes clouds have. A puff is how far aside its middle is, how high above the floor, and its radius: all in halves
  //: of the cloud's width.
  static SHAPES = [
    [[-0.78, 0.2, 0.22], [-0.36, 0.46, 0.4], [0.24, 0.62, 0.5], [0.74, 0.24, 0.26]],
    [[-0.74, 0.26, 0.26], [-0.22, 0.62, 0.48], [0.36, 0.42, 0.38], [0.8, 0.18, 0.2]],
    [[-0.8, 0.18, 0.2], [-0.44, 0.38, 0.34], [0.02, 0.66, 0.46], [0.48, 0.42, 0.34], [0.82, 0.18, 0.18]],
    [[-0.7, 0.3, 0.3], [-0.1, 0.5, 0.42], [0.42, 0.62, 0.42], [0.8, 0.22, 0.2]],
    [[-0.76, 0.22, 0.24], [-0.3, 0.56, 0.36], [0.16, 0.7, 0.42], [0.6, 0.36, 0.36]],
  ];
  //: What part of its radius a puff keeps however low the cloud is: it comes down, but does not shrink as much.
  static LEAST = 0.35;

  /**
   * `clouds` are {x, foot, half, shape, squash}: the middle, the floor and half the width in pixels, one of the shapes, and
   * what part of that shape's height the cloud has. `lining` are rounds {x, y, r} of plain shadow under them all, for between
   * two clouds there may be a slit. `behind` are the clouds farther off: over them the outline is a soft one.
   */
  constructor(clouds, seed, { lining = [], behind = null } = {}) {
    Object.assign(this, { seed, behind });
    const laid = clouds.map((cloud) => ({ foot: cloud.foot, puffs: Cumulus.puffs(cloud) })).sort((one, other) => one.foot - other.foot);
    const under = lining.map((round) => ({ foot: Math.ceil(round.y + round.r), puffs: [round] }));
    const edges = [...laid, ...under].map((one) => Cumulus.edges(one));
    const least = (side) => Math.min(...edges.map((one) => one[side]));
    const most = (side) => Math.max(...edges.map((one) => one[side]));
    // The margin is for the outline: every pixel painted has a neighbour on each side.
    this.canvas = new Canvas(least('left') - 4, least('top') - 4, most('right') + 5, most('foot') + 5);
    //: Whose a pixel is — a cloud's by its number from the farthest, the lining's, or nobody's — and its tone.
    this.owner = new Int16Array(this.canvas.cells.length);
    this.tones = new Int8Array(this.canvas.cells.length);
    for (const round of lining) this.shade(round);
    laid.forEach((cloud, order) => this.lay(cloud, order + 2));
    this.paint();
  }

  /** What part of its height a cloud may have to be no taller than `room`. */
  static squash({ shape, half }, room) {
    return Math.min(...Cumulus.SHAPES[shape].map(([, up, part]) => (room / half - part * Cumulus.LEAST) / (up + part * (1 - Cumulus.LEAST))));
  }

  /** The puffs of a cloud, the higher first: those are the farther. Its shades are rings inside a puff, moved towards the light. */
  static puffs({ x, foot, half, shape, squash }) {
    return Cumulus.SHAPES[shape].map(([aside, up, part]) => {
      const r = part * half * (Cumulus.LEAST + (1 - Cumulus.LEAST) * squash);
      const rings = [3, 2, 1].map((tone) => ({ tone, x: r * tone * 0.07, y: r * tone * 0.12, reach: (r * (1 - tone * 0.125)) ** 2 }));
      return { x: x + aside * half, y: foot - up * half * squash, r, rings };
    }).sort((one, other) => one.y - other.y);
  }

  static edges({ foot, puffs }) {
    return { left: Math.floor(Math.min(...puffs.map((one) => one.x - one.r))), right: Math.ceil(Math.max(...puffs.map((one) => one.x + one.r))),
             top: Math.floor(Math.min(...puffs.map((one) => one.y - one.r))), foot };
  }

  /** The tone of a cloud at a pixel; -1 where there is none of it. */
  static tone(puffs, x, y) {
    let tone = -1;
    puffs.forEach((puff, order) => {
      const [dx, dy] = [x + 0.5 - puff.x, y + 0.5 - puff.y];
      const away = dx * dx + dy * dy;
      if (away > puff.r * puff.r) {
        // Under a puff the cloud goes down to its floor.
        if (tone < 0 && dy > 0 && Math.abs(dx) < puff.r * 0.9) tone = 0;
        return;
      }
      const ring = puff.rings.find((one) => (dx + one.x) ** 2 + (dy + one.y) ** 2 <= one.reach);
      const own = ring ? ring.tone : 0;
      // The curl is the upper left edge of a puff, where it lies on a farther one.
      if (order > 0 && tone >= 0 && dy < 0 && dx < puff.r * 0.35 && away > (puff.r - 1.15) ** 2) tone = Cumulus.CURL;
      else tone = tone === Cumulus.CURL ? own : Math.max(tone, own);
    });
    return tone;
  }

  take(x, y, whose, tone) {
    const at = this.canvas.spot(x, y);
    this.owner[at] = whose;
    this.tones[at] = tone;
  }

  /** A round of the lining. */
  shade({ x: middle, y: level, r }) {
    for (let y = Math.floor(level - r); y < level + r; y += 1) {
      for (let x = Math.floor(middle - r); x < middle + r; x += 1) {
        if (Math.hypot(x + 0.5 - middle, y + 0.5 - level) <= r) this.take(x, y, 1, 1);
      }
    }
  }

  /** One cloud over those laid before it. */
  lay({ foot, puffs }, number) {
    const { left, right, top } = Cumulus.edges({ foot, puffs });
    const row = [...puffs].sort((one, other) => one.x - other.x);
    for (let x = left; x <= right; x += 1) {
      const floor = foot - Chance.smooth(x / 4 + this.seed, number) * 2;
      // From the middle of one puff to the middle of the next the cloud is whole: there is no slit in it.
      const next = row.findIndex((puff) => puff.x > x);
      const [one, other] = [row[next - 1], row[next]];
      const whole = next > 0 ? Math.round(one.y + ((other.y - one.y) * (x - one.x)) / (other.x - one.x)) : foot;
      for (let y = top; y < floor; y += 1) {
        const tone = Math.max(Cumulus.tone(puffs, x, y), y >= whole ? 0 : -1);
        // At its floor a cloud lies in its own shadow, and only there.
        if (tone === Cumulus.CURL) this.take(x, y, number, tone);
        else if (tone >= 0) this.take(x, y, number, floor - y > 3 ? Math.max(tone, 1) : Math.min(tone, 1));
      }
    }
  }

  paint() {
    const { canvas: { width, cells, left, top }, owner, tones, behind } = this;
    const [edge, rim, ...inks] = [Cumulus.EDGE, Cumulus.RIM, ...Cumulus.TONES].map((colour) => Tint.packed(colour));
    for (let at = 0; at < cells.length; at += 1) {
      const mine = owner[at];
      if (!mine) continue;
      const least = Math.min(mine, owner[at - width], owner[at - 1], owner[at + 1], owner[at + width]);
      // The edge of a nearer cloud shows on a farther one: that is how one sees where the one ends.
      if (least) cells[at] = least < mine ? rim : inks[tones[at]];
      else cells[at] = behind && behind.holds(left + (at % width), top + Math.floor(at / width)) ? rim : edge;
    }
  }

  /** Whether there is a cloud at a pixel wherever they drift. */
  holds(x, y) {
    return [-3, 0, 3].every((aside) => this.owner[this.canvas.spot(x + aside, y)] > 0);
  }
}

/**
 * Clouds over a piece of the map `wide` and `tall` pixels large, as a few pictures that drift apart: the farther first. They
 * are painted from the corner of that piece, so wherever it is moved they are the same ones and are not painted anew.
 */
class Bank {
  constructor(wide, tall, seed) {
    Object.assign(this, { wide, tall, seed });
  }

  get node() {
    const pictures = this.layers.map(({ canvas }) => canvas.node);
    for (const picture of pictures) picture.setAttribute('class', 'drift');
    return Svg.el('g', {}, ...pictures);
  }
}

/** A heap of clouds that hides what lies under it: rows of them, each a step aside of the one behind. */
class Heap extends Bank {
  //: In pixels: from row to row, from cloud to cloud, how far the heap goes past the piece it covers, how deep the first row's
  //: floor lies in that, and how tall a cloud may be. `lined` is what must not show through for sure: how far inside the
  //: piece its edges are.
  static YARD = { row: 13, step: 36, over: 4, first: 17, most: 22, lined: { left: 1, right: 1, top: 0, foot: 2 } };
  //: A house's name ends before its row does, and so does the lining.
  static ROWS = { row: 12, step: 30, over: 1, first: 15, most: 19, lined: { left: 0, right: 3, top: 2, foot: 2 } };
  //: The rounds of the lining: how far they are one from another and the outer ones from the edge of what they cover, how
  //: large the least of them is, and how much larger another may be. Any smaller, they leave a slit or a bare corner; any
  //: larger, they reach the open house beside a castle that stands between two pixels.
  static ROUND = { apart: 10, deep: 5.5, least: 8, more: 0.5 };

  /** `roof` is how far below the top of the piece the clouds must end, where something above it stays in sight. */
  constructor(wide, tall, seed, size, roof = null) {
    super(wide, tall, seed);
    Object.assign(this, { size, roof });
  }

  get layers() {
    const rows = this.rows();
    const half = Math.ceil(rows.length / 2);
    const far = new Cumulus(rows.slice(0, half).flat(), this.seed, { lining: this.lining() });
    const near = rows.slice(half).flat();
    return near.length ? [far, new Cumulus(near, this.seed + 1, { behind: far })] : [far];
  }

  /** The clouds row by row, the farther first. */
  rows() {
    const { row: down, step, over, first, most } = this.size;
    const [left, top] = [-over, -2];
    const [wide, tall] = [this.wide + over * 2, this.tall + Math.ceil(over / 2) - top];
    const chance = (one, other) => Chance.at(one * 13 + this.seed * 7, other * 29 + this.seed * 3);
    const many = Math.max(1, Math.round((tall - first) / down) + 1);
    return Array.from({ length: many }, (_, row) => {
      const level = top + (many === 1 ? tall : first + (row * (tall - first)) / (many - 1));
      const across = Math.max(1, Math.round(wide / step) - (row % 2 && wide > step * 1.6 ? 1 : 0));
      // The farthest row is a little narrower: the upper corners of the heap are round.
      const inset = row ? 0 : over / 2;
      return Array.from({ length: across }, (__, order) => {
        const half = Math.round(Math.min(wide / 2, (wide / across) * (0.6 + chance(row + 1, order + 1) * 0.12)));
        const shape = Math.floor(chance(row + 2, order + 8) * Cumulus.SHAPES.length);
        const middle = across === 1 ? wide / 2 : inset + half + (order * (wide - inset * 2 - half * 2)) / (across - 1);
        // Below the piece may stand what is in sight: no floor lies lower than the last row's.
        const foot = Math.min(top + tall, Math.round(level + (chance(row + 9, order + 4) - 0.5) * down * 0.3));
        const room = this.roof === null ? 1 : Cumulus.squash({ shape, half }, foot - this.roof);
        return { x: Math.round(left + middle + (chance(row + 5, order + 2) - 0.5) * down * 0.35), foot, half, shape,
                 squash: Math.min(1, most / half, room) };
      });
    });
  }

  /** The shadow under the heap: rounds side by side, so that its edge is as puffy as that of a cloud. */
  lining() {
    const { lined, lined: { left, top } } = this.size;
    const { apart, deep, least, more } = Heap.ROUND;
    const [wide, tall] = [this.wide - left - lined.right - deep * 2, this.tall - top - lined.foot - deep * 2];
    const [across, down] = [wide, tall].map((long) => Math.max(1, Math.ceil(long / apart)));
    const rounds = [];
    for (let row = 0; row <= down; row += 1) {
      for (let order = 0; order <= across; order += 1) {
        rounds.push({ x: left + deep + (wide * order) / across, y: top + deep + (tall * row) / down,
                      r: least + Chance.at(order * 7 + this.seed, row * 11 + this.seed * 3) * more });
      }
    }
    return rounds;
  }
}

/** A low mist at the foot of the walls and along their sides: what stands between them stays in sight. */
class Mist extends Bank {
  get layers() {
    return [this.sides(), this.low()].filter((clouds) => clouds.length).map((clouds, order) => new Cumulus(clouds, this.seed + order));
  }

  chance(number) {
    return Chance.at(number * 13 + this.seed, this.seed * 3 + 1);
  }

  shape(number) {
    return Math.floor(this.chance(number) * Cumulus.SHAPES.length);
  }

  low() {
    const clouds = [];
    for (let x = 2; x < this.wide + 2; x += clouds[clouds.length - 1].half * 1.25) {
      const order = clouds.length;
      clouds.push({ x: Math.round(x), foot: this.tall + 7 + Math.round(this.chance(order + 20) * 4),
                    half: Math.round(15 + this.chance(order) * 9), shape: this.shape(order + 40), squash: 0.62 });
    }
    return clouds;
  }

  sides() {
    const clouds = [];
    for (let foot = this.tall - 9; foot > 14; foot -= 20) {
      for (const x of [-4, this.wide + 4]) {
        const order = clouds.length;
        clouds.push({ x: Math.round(x + (this.chance(order + 60) - 0.5) * 5), foot, half: Math.round(11 + this.chance(order + 80) * 5),
                      shape: this.shape(order + 100), squash: 0.6 });
      }
    }
    return clouds;
  }
}

/** The golden padlock of DSM's stand, painted from its own corner. */
class Padlock {
  get node() {
    const canvas = new Canvas(0, 0, GateStand.LOCK[0].length, GateStand.LOCK.length);
    canvas.stamp(GateStand.LOCK, 0, 0, GateStand.INKS);
    return canvas.node;
  }
}

/** The clouds that lie on the map at one drawing of it. */
class Clouds {
  /** `before` are those of the drawing before this one: a cloud that lay there drifts on, and only a new one gathers. */
  constructor(before) {
    //: What the onlooker might do in each network then, by its key.
    this.before = new Map(before ? [...before.lying].map(([key, { state }]) => [key, state]) : []);
    //: What lies now, by the key of a network: what the onlooker may do there, and the node.
    this.lying = new Map();
    this.fresh = 0;
    this.node = Svg.el('g', { class: 'clouds' });
    // They all drift by one clock, or a redraw would throw them back to where they began.
    this.node.style.setProperty('--since', `-${(performance.now() / 1000).toFixed(2)}s`);
  }

  //: What lies over a castle, by the verdict on its network: nothing, where the onlooker is at home or goes in freely.
  static OVER = { home: null, open: null, ports: Clouds.walls, some: Clouds.walls, hosts: Clouds.rows, shut: Clouds.yard };

  //: How far below the top of its piece a cloud ends when an open house stands above it, in pixels: a pixel higher than that
  //: top is still under the house and its name.
  static UNDER = -1;

  /** The verdict on one network. When there is none, or one that nobody can draw, it is "shut": it must not look open. */
  static verdict(verdicts, key) {
    const told = verdicts.get(key);
    return told && told.state in Clouds.OVER ? told : { state: 'shut' };
  }

  /** The clouds over a castle, by the verdict on its network. */
  over(castle, { state, hosts }) {
    this.lay(castle.segment.key, state, Clouds.OVER[state](castle, hosts));
  }

  //: Beside the pier's own place: what a heap hides of it, off the words that stand there, where its padlock hangs, and the
  //: pier itself, for a mist.
  static PIER = { heap: { x: -66, y: -34, width: 60, height: 62 }, lock: { x: -48, y: -22, width: 24, height: 6 },
                  mist: { x: -30, y: -18, width: 62, height: 40 } };

  /** The clouds over the pier: the way out to the internet. It has no board, so the padlock lies on the cloud itself. */
  overPier(key, pier, state) {
    const at = (name) => ({ ...Clouds.PIER[name], x: pier.x + Clouds.PIER[name].x, y: pier.y + Clouds.PIER[name].y });
    if (state === 'shut') this.lay(key, state, [Clouds.heap(at('heap'), key, Heap.ROWS), Clouds.lock(at('lock'))]);
    else this.lay(key, state, [Clouds.mist(at('mist'), key)]);
  }

  lay(key, state, clouds) {
    const fresh = this.before.get(key) !== state;
    const node = Svg.el('g', { class: fresh ? 'cloud fresh' : 'cloud', 'data-cloud': key, 'data-state': state }, ...clouds);
    // New ones gather one after another.
    if (fresh) node.style.setProperty('--turn', this.fresh);
    this.fresh += fresh ? 1 : 0;
    this.lying.set(key, { state, node });
    this.node.append(node);
  }

  /** The clouds over a network part, so that one sees who is there, or close again. */
  part(key, on) {
    const cloud = this.lying.get(key);
    if (cloud) cloud.node.classList.toggle('parted', on);
  }

  // --- what lies where ----------------------------------------------------------------------------
  /** Clouds in a yard lie behind the front wall of the castle and its gate: those are drawn over them once more. */
  static inside({ box, gate, segment: { colour } }, heaps) {
    return [...heaps, Gallery.picture(Rampart, { box, gate, colour })];
  }

  /** The whole yard, from the foot of the back wall to behind the front one. */
  static yard(castle) {
    const { x, y, width, height } = castle.box;
    const yard = { x: x + Look.MARGIN, y: y + 10, width: width - Look.MARGIN * 2, height: height - 32 };
    return Clouds.inside(castle, [Clouds.heap(yard, castle.segment.key, Heap.YARD)]);
  }

  /**
   * Over the houses of the machines one may not reach: neighbours lie under one cloud, and it keeps off the name of an open
   * one above. With nobody at home in the yard there is no telling who is who: it is all in clouds. And where everyone who is
   * at home may be reached, there is still a mist at the walls: it is not the whole network that is open.
   */
  static rows(castle, hosts) {
    const open = new Set(hosts.map((host) => host.device));
    const home = castle.devices.map((device) => castle.rowOf(device.key));
    if (!home.length || !home[0]) return Clouds.yard(castle);
    const runs = [];
    let run = null;
    castle.devices.forEach((device, order) => {
      const first = order % castle.rows === 0;
      if (first || open.has(device.key)) run = null;
      if (open.has(device.key)) return;
      if (!run) {
        run = { ...home[order], height: 0, roof: first ? null : Clouds.UNDER };
        runs.push(run);
      }
      run.height += Look.ROW.height;
    });
    if (!runs.length) return Clouds.walls(castle);
    return Clouds.inside(castle, runs.map(({ roof, ...box }, order) => Clouds.heap(box, castle.segment.key, Heap.ROWS, roof, order * 7)));
  }

  static walls(castle) {
    return [Clouds.mist(castle.box, castle.segment.key)];
  }

  static heap(box, key, size, roof = null, turn = 0) {
    return Clouds.placed(Gallery.picture(Heap, Clouds.pixel(box.width), Clouds.pixel(box.height), Clouds.seed(key) + turn, size, roof), box);
  }

  static mist(box, key) {
    return Clouds.placed(Gallery.picture(Mist, Clouds.pixel(box.width), Clouds.pixel(box.height), Clouds.seed(key)), box);
  }

  /** The padlock hangs by its shackle on the lower edge of a board, and hides no letter of it. */
  static lock(board) {
    const wide = GateStand.LOCK[0].length * Canvas.SIZE;
    return Clouds.placed(Gallery.picture(Padlock), { x: board.x + (board.width - wide) / 2, y: board.y + board.height - 4 });
  }

  /** A picture painted from its own corner, with that corner at a place on the map: on a whole pixel, as everything is. */
  static placed(picture, { x, y }) {
    picture.setAttribute('transform', `translate(${Clouds.pixel(x) * Canvas.SIZE} ${Clouds.pixel(y) * Canvas.SIZE})`);
    return picture;
  }

  static pixel(value) {
    return Math.round(value / Canvas.SIZE);
  }

  /** Every network has clouds of its own, and the same ones each time. */
  static seed(key) {
    return [...key].reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) % 9973, 7);
  }
}
