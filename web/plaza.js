'use strict';

/*
 * The router's square: cobbles laid in rings, a kerb with an opening for every road, and in the middle the Guardian, a
 * giant of stone with one eye. Carts ride round him, and the eye follows them.
 *
 * Where the eye looks and when it blinks is the page's to say (MapPage.watch); here is only the eye itself.
 */

class Plaza extends Builder {
  //: Where the Guardian's feet stand and where the board with the name starts, both below the middle, in pixels.
  static FEET = 14;
  static LABEL = 18;
  static CORNER = 10;
  //: How wide one ring of the paving is.
  static RING = 6;
  static PAVING = [['#cfc6b6', '#e4dccd', '#b4ab9b'], ['#c6bcac', '#dad1c2', '#aaa08f'], ['#d7cebd', '#ebe4d6', '#bcb29f'],
                   ['#c9beb4', '#ddd4cb', '#ada298']];
  //: Every third ring is darker: that is how one sees the stones are laid in rings.
  static BAND = [['#b5a48f', '#cab9a4', '#988671'], ['#ab9a84', '#c1b09a', '#8e7d68']];
  static SEAM = '#8b8070';
  static BOARD = '#6b4a2a';

  /** Where a square of this size stands on the canvas: its middle and its edges, in pixels. */
  static box(at, size) {
    const half = (side) => Math.round(size[side] / Canvas.SIZE / 2);
    const [x, y] = [Math.round(at.x / Canvas.SIZE), Math.round(at.y / Canvas.SIZE)];
    return { x, y, left: x - half('width'), right: x + half('width'), top: y - half('height'), foot: y + half('height') };
  }

  /** The openings in the kerb: which side a road comes in by, where, and half its width, in pixels. */
  static gates(corridors, access) {
    return corridors.map((corridor) => {
      const style = Look.lane(Look.widest(corridor.ways), access);
      const end = corridor.spine[corridor.spine.length - 1];
      return style && { side: Plaza.side(corridor), at: (corridor.flat ? end.y : end.x) / Canvas.SIZE,
                        half: Road.wide(style.size) / Canvas.SIZE / 2 };
    }).filter(Boolean);
  }

  /** The side of the square a road comes in by. */
  static side(corridor) {
    if (corridor.flat) return corridor.side > 0 ? 'right' : 'left';
    return corridor.side > 0 ? 'foot' : 'top';
  }

  constructor(box, gates) {
    super();
    Object.assign(this, box);
    this.gates = gates;
    this.canvas = new Canvas(this.left - 8, this.top - 10, this.right + 8, this.foot + 8);
  }

  get node() {
    this.ground();
    this.fringe();
    const guardian = new Guardian(this.canvas, this.x, this.y + Plaza.FEET);
    guardian.draw();
    return Svg.el('g', { class: 'plaza' }, this.canvas.node, ...guardian.eye());
  }

  ground() {
    for (let y = this.top - 1; y <= this.foot; y += 1) {
      for (let x = this.left - 1; x <= this.right; x += 1) {
        const deep = this.deep(x, y);
        if (this.open(x, y)) {
          if (deep > 0) this.canvas.put(x, y, this.paving(x, y));
        } else if (deep > -1) {
          this.canvas.put(x, y, deep < 0 ? Grass.INKS.deep : (this.kerb(x, y, deep) || this.paving(x, y)));
        }
      }
    }
  }

  /** How far from a pixel to the edge of the square; below zero outside. */
  deep(x, y) {
    const [across, down] = [x + 0.5, y + 0.5];
    const dx = Math.max(this.left + Plaza.CORNER - across, across - this.right + Plaza.CORNER, 0);
    const dy = Math.max(this.top + Plaza.CORNER - down, down - this.foot + Plaza.CORNER, 0);
    if (dx && dy) return Plaza.CORNER - Math.hypot(dx, dy);
    return Math.min(across - this.left, this.right - across, down - this.top, this.foot - down);
  }

  /** Whether a road comes in here: there is no kerb then. */
  open(x, y) {
    return this.gates.some(({ side, at, half }) => {
      const flat = side === 'left' || side === 'right';
      const edge = flat ? x : y;
      const near = side === 'left' || side === 'top' ? edge - this[side] : this[side] - 1 - edge;
      return near < 5 && Math.abs((flat ? y : x) + 0.5 - at) < half - 2.4;
    });
  }

  /** The colour of the kerb at a pixel; null where the paving has begun. */
  kerb(x, y, deep) {
    const { rim, lit, base } = Road.KERB;
    if (deep < 1) return rim;
    if (deep >= 3.8) return null;
    if (deep >= 3) return Road.SEAM;
    const upright = Math.min(x - this.left, this.right - x) < Math.min(y - this.top, this.foot - y);
    if (Builder.mod(upright ? y : x, 7) === 0) return Road.SEAM;
    return (upright ? x < this.x : y < this.y) ? lit : base;
  }

  /** A stone of the paving: the rings spread from the Guardian's feet. */
  paving(x, y) {
    const [dx, dy] = [x + 0.5 - this.x, y + 0.5 - (this.y + Plaza.FEET - 4)];
    const far = Math.hypot(dx, dy);
    const ring = Math.floor(far / Plaza.RING);
    const round = 2 * Math.PI * (ring + 0.5) * Plaza.RING;
    const many = Math.max(6, Math.round(round / 9));
    const along = ((Math.atan2(dy, dx) / (2 * Math.PI) + 1.5) * many + (ring & 1) * 0.5) % many;
    const beside = (along % 1) * (round / many);
    const inner = far - ring * Plaza.RING;
    if (inner < 1 || beside < 1) return Plaza.SEAM;
    const set = ring % 3 === 2 ? Plaza.BAND : Plaza.PAVING;
    const [base, lit, dark] = set[Math.floor(Chance.at(Math.floor(along) + ring * 37, ring) * set.length)];
    // Light from the upper left: below the middle a stone's inner edge is the light one, above it the outer.
    const below = (dx * 0.45 + dy * 0.9) / far;
    if (inner < 2) return below > 0.25 ? lit : base;
    if (inner > Plaza.RING - 1) return below < -0.25 ? lit : dark;
    return Chance.at(x, y) > 0.95 ? dark : base;
  }

  /** Grass along the square's edges, but not across the roads. */
  fringe() {
    let number = 500;
    const step = () => {
      number += 1;
      return 7 + Chance.at(number, 3) * 9;
    };
    for (const side of ['top', 'foot']) {
      for (let x = this.left + 9; x < this.right - 8; x += step()) this.tuft(x, this[side] + (side === 'top' ? 0 : 1), number);
    }
    for (const side of ['left', 'right']) {
      for (let y = this.top + 12; y < this.foot - 8; y += step()) this.tuft(this[side] + (side === 'left' ? -1 : 1), y, number);
    }
  }

  tuft(x, y, number) {
    const close = this.gates.some(({ side, at, half }) => {
      const flat = side === 'left' || side === 'right';
      return Math.abs((flat ? x : y) - this[side]) < 5 && Math.abs((flat ? y : x) - at) < half + 3;
    });
    if (!close) Grass.tuft(this.canvas, x, y, number);
  }
}

/** The Guardian: a giant of stone with one eye, his fists on the paving. He watches whoever rides by. */
class Guardian extends Builder {
  static STONE = ['#24221d', '#4a463c', '#6b6658', '#8d8777', '#afa997', '#d5cfbd'];
  //: How far above his feet the middle of the eye is, in pixels, and how far from it the pupil strays each way, in units
  //: of the map: farther, it would leave the opening.
  static EYE = 35;
  static GAZE = { x: 10, y: 2.1 };
  //: The eye's opening: # is the eye, a dot is the lid.
  static HOLE = ['..#############..', '.###############.', '#################', '#################', '#################', '.###############.',
                 '..#############..'];
  static DARK = { above: '#0f0b16', below: '#1d1528' };
  static PUPIL = ['..ooo..', '.oyyyo.', 'oywkkyo', 'oykkkyo', 'oykkkyo', '.oYyYo.', '..ooo..'];
  static GOLD = { o: '#8f5a10', y: '#ffd34d', Y: '#f3ad2e', k: '#1c1209', w: '#fffbe0' };

  /** He is painted on the square's own canvas; `x` is his middle and `foot` the ground he stands on, in pixels. */
  constructor(canvas, x, foot) {
    super();
    Object.assign(this, { canvas, x, foot, stone: Guardian.STONE });
    const rows = Guardian.HOLE;
    const y = foot - Guardian.EYE;
    this.hole = { y, left: x - (rows[0].length - 1) / 2, top: y - (rows.length - 1) / 2, width: rows[0].length, height: rows.length };
  }

  /** The middle of the eye of a square that stands in this box, in units of the map. */
  static sight(box) {
    return { x: (box.x + 0.5) * Canvas.SIZE, y: (box.y + Plaza.FEET - Guardian.EYE + 0.5) * Canvas.SIZE };
  }

  static CRACK = ['....................g.', 'g..................gg.', '.g................g...', '.gg....................', '...g...................'];

  draw() {
    const { x, foot } = this;
    this.fall(x, foot + 1, 25);
    for (const side of [-1, 1]) this.rock(x + side * 7, foot - 5, 5, 6, side + 2);
    this.rock(x, foot - 20, 13, 11, 4);
    this.canvas.stamp(Guardian.CRACK, x - 11, foot - 20, Builder.inks(this.stone));
    // A sign on his chest glows with the same gold as the eye.
    this.canvas.stamp(['...o...', '..oyo..', '.oywyo.', 'oyyyyyo', '.oyYyo.', '..oYo..', '...o...'], x - 3, foot - 20, Guardian.GOLD);
    for (const side of [-1, 1]) {
      this.rock(x + side * 17, foot - 16, 5, 9, side + 8);
      this.rock(x + side * 17, foot - 6, 6, 6, side + 11);
      this.rock(x + side * 16, foot - 26, 7, 7, side + 14, 1);
    }
    this.rock(x, foot - 35, 12, 10, 20);
    this.socket();
    this.rock(x, foot - 43, 14, 4, 21, 1);
  }

  inside(x, y) {
    const row = Guardian.HOLE[y - this.hole.top];
    return Boolean(row) && row[x - this.hole.left] === '#';
  }

  /** The socket: dark inside, the lids around it. */
  socket() {
    const { y: middle, left, top, width, height } = this.hole;
    const near = (x, y, far) => {
      for (let dy = -far; dy <= far; dy += 1) {
        for (let dx = -far; dx <= far; dx += 1) {
          if (Math.abs(dx) + Math.abs(dy) <= far && this.inside(x + dx, y + dy)) return true;
        }
      }
      return false;
    };
    for (let y = top - 3; y < top + height + 3; y += 1) {
      for (let x = left - 3; x < left + width + 3; x += 1) {
        if (this.inside(x, y)) this.canvas.put(x, y, y > middle ? Guardian.DARK.below : Guardian.DARK.above);
        else if (near(x, y, 1)) this.put(x, y, this.stone, 0);
        else if (near(x, y, 2)) this.put(x, y, this.stone, y < middle ? 5 : 4);
        else if (near(x, y, 3) && y < middle) this.put(x, y, this.stone, 1);
      }
    }
  }

  /** What moves: the pupil, the lids once more above it, and the closed lid. */
  eye() {
    return [Svg.el('g', { class: 'pupil' }, this.pupil()), this.lids(), this.shut()];
  }

  pupil() {
    const rows = Guardian.PUPIL;
    const [left, top] = [this.x - Math.floor(rows[0].length / 2), this.hole.y - Math.floor(rows.length / 2)];
    const canvas = new Canvas(left, top, left + rows[0].length, top + rows.length);
    canvas.stamp(rows, left, top, Guardian.GOLD);
    return canvas.node;
  }

  /** The lids laid over the pupil: it slips behind them instead of climbing onto the stone. */
  lids() {
    const { left, top, width, height } = this.hole;
    const far = 8;
    const canvas = new Canvas(left - far, top - far, left + width + far, top + height + far);
    canvas.take(this.canvas, (x, y) => !this.inside(x, y));
    return canvas.node;
  }

  /** The closed lid: shown for the moment of a blink. */
  shut() {
    const { y: middle, left, top, width, height } = this.hole;
    const canvas = new Canvas(left, top, left + width, top + height);
    for (let y = top; y < top + height; y += 1) {
      for (let x = left; x < left + width; x += 1) {
        if (this.inside(x, y)) canvas.put(x, y, this.stone[y === middle + 1 ? 0 : (y < middle ? 3 : 2)]);
      }
    }
    const node = canvas.node;
    node.classList.add('shut');
    node.setAttribute('visibility', 'hidden');
    return node;
  }
}

/** The way carts take across the square: round the Guardian, never through him. */
class Round {
  //: How far the way keeps from the square's edges, in pixels. A rider is three times as tall as the wheels: at the top
  //: he leans out past the edge, but no wheel runs over the Guardian's head; at the foot he passes just under the name.
  static ROOM = { side: 7, top: 10, foot: 5 };

  constructor(box) {
    const size = Canvas.SIZE;
    const { side, top, foot } = Round.ROOM;
    this.left = (box.left + side) * size;
    this.right = (box.right - side) * size;
    this.top = (box.top + top) * size;
    this.foot = (box.foot - foot) * size;
  }

  /** Where a road comes out onto the way round. */
  meet(corridor) {
    const end = corridor.spine[corridor.spine.length - 1];
    const keep = (value, least, most) => Math.max(least, Math.min(most, value));
    const side = this[Plaza.side(corridor)];
    return corridor.flat ? { x: side, y: keep(end.y, this.top, this.foot) } : { x: keep(end.x, this.left, this.right), y: side };
  }

  /**
   * The whole way of a cart: from one castle's gate to the square, round it the shorter way, and out to the other gate.
   * No `from` or no `to` is the router himself: the way starts or ends on the square.
   */
  path(from, to) {
    const road = (corridor) => [...corridor.spine.slice(0, -1), this.meet(corridor)];
    if (!to) return road(from);
    if (!from) return road(to).reverse();
    return [...road(from), ...this.between(this.meet(from), this.meet(to)), ...road(to).reverse()];
  }

  /** The corners of the way round that lie between two of its points, going the shorter way. */
  between(from, to) {
    const { left, right, top, foot } = this;
    const [wide, tall] = [right - left, foot - top];
    const whole = 2 * (wide + tall);
    // How far round a point is, clockwise from the upper left corner.
    const place = (point) => {
      if (point.y === top) return point.x - left;
      if (point.x === right) return wide + point.y - top;
      if (point.y === foot) return wide + tall + right - point.x;
      return 2 * wide + tall + foot - point.y;
    };
    const ahead = (one, other) => Builder.mod(place(other) - place(one), whole);
    const corners = [{ x: left, y: top }, { x: right, y: top }, { x: right, y: foot }, { x: left, y: foot }];
    const forth = ahead(from, to) <= whole / 2;
    const far = (corner) => (forth ? ahead(from, corner) : ahead(corner, from));
    const reach = forth ? ahead(from, to) : ahead(to, from);
    return corners.filter((corner) => far(corner) > 0 && far(corner) < reach).sort((one, other) => far(one) - far(other));
  }
}
