'use strict';

/*
 * The carts: who is on the roads right now. Who rides, where to and in what colour is the page's to say; here is only
 * the drawing. A cart has four views — to the right, to the left, towards us and away — and two steps of each: its
 * wheels turn.
 */

class Cart extends Builder {
  static VIEWS = ['right', 'left', 'front', 'back'];
  static STEPS = 2;
  //: How much of the road, in units of the map, one step takes.
  static STRIDE = 9;
  //: The room of one view in pixels: to the sides of the middle, up from the ground and under it.
  static CELL = { side: 13, tall: 26, under: 3 };
  //: How far below the middle of the road the ground under the wheels is, in pixels.
  static GROUND = 5;

  static INKS = {
    o: '#2a1a10', u: '#3d2816', v: '#6b4526', w: '#94653a', W: '#c4935a', h: '#e8bd72', f: '#f6ecd2', g: '#ffd34d',
  };

  //: A rider the map does not know: a crate with a question mark on it instead of a device. An empty cart would read as
  //: a fault, and a crate says what is true — somebody rides, and we do not know who.
  static STRANGER = null;
  static CRATE = ['............', '.wwwwwwwwww.', '.wWWWWWWWWv.', '.wWwffffwvv.', '.wWfvwwffvv.', '.wWwwwffwvv.',
                  '.wWwwffwwvv.', '.wWwwwwwwvv.', '.wWwwffwwvv.', '.wvvvvvvvvv.', '.vvvvvvvvvv.', '............'];

  /** `colour` is the castle's the cart set out from; `load` is what stands on it — {rows, inks} — or STRANGER. */
  constructor(colour, load) {
    super();
    const [, deep, dark, base, lit] = Builder.ramp(colour);
    this.inks = { ...Cart.INKS, c: base, C: lit, k: dark, K: deep };
    this.load = load === Cart.STRANGER ? { rows: Cart.CRATE, inks: this.inks } : load;
  }

  /** Every view and step in one row: the map shows them one at a time, see Ride. */
  get node() {
    const { VIEWS, STEPS, CELL } = Cart;
    const wide = CELL.side * 2;
    this.canvas = new Canvas(0, -CELL.tall, wide * VIEWS.length * STEPS, CELL.under);
    VIEWS.forEach((view, order) => {
      for (let step = 0; step < STEPS; step += 1) {
        this.x = (order * STEPS + step) * wide + CELL.side;
        //: To the left everything is the same as to the right, only mirrored.
        this.mirrored = view === 'left';
        if (view === 'left' || view === 'right') this.side(step);
        else this.face(step);
      }
    });
    const { node } = this.canvas;
    node.setAttribute('data-boxes', JSON.stringify(VIEWS.map((view, order) => this.box(order * STEPS * wide, STEPS * wide, wide))));
    return node;
  }

  /** What a view takes over both of its steps, from its middle and from the ground: where the mouse finds it. No shadow. */
  box(from, many, wide) {
    const { CELL } = Cart;
    const box = { left: wide, top: CELL.under, right: 0, foot: -CELL.tall };
    for (let y = -CELL.tall; y < CELL.under; y += 1) {
      for (let x = from; x < from + many; x += 1) {
        if (this.canvas.cells[this.canvas.spot(x, y)] >>> 24 < 255) continue;
        const across = (x - from) % wide;
        Object.assign(box, { left: Math.min(box.left, across), right: Math.max(box.right, across + 1),
                             top: Math.min(box.top, y), foot: Math.max(box.foot, y + 1) });
      }
    }
    return { ...box, left: box.left - CELL.side, right: box.right - CELL.side };
  }

  static SIDE = {
    back: ['..oooooooooooooooo..', '..ovvvvvvvvvvvvvvo..', '..ouuuuuuuuuuuuuuo..'],
    front: ['oo................oo', 'oWo..............oWo', 'oWo..............owo', 'oWoooooooooooooooowo', 'oWCCCCCCCCCCCCCCCCwo',
            'oWccccckccccccckccwo', 'oWccccckccccccckccwo', 'owkkkkkKkkkkkkkKkkvo', 'ovwwwwwwwwwwwwwwwwvo', '.oooooooooooooooooo.'],
  };

  //: Seen from the front, the posts stand behind the load: the widest loads, of twelve pixels, do not fit between them.
  static FACE = {
    back: ['oooooooooooooooo', 'oWovvvvvvvvvvoWo', 'oWouuuuuuuuuuowo'],
    front: ['oWoooooooooooowo', 'oWCCCCCCCCCCCCwo', 'oWccccckccccccwo', 'oWccccckccccccwo', 'owkkkkkKkkkkkkvo', 'ovwwwwwwwwwwwwvo', '.oooooooooooooo.'],
  };

  side(step) {
    this.shadow(-10, 9);
    this.body(Cart.SIDE);
    this.wheel(-6, step);
    this.wheel(5, step);
  }

  face(step) {
    this.shadow(-8, 7);
    this.tyre(-8, step);
    this.tyre(5, step);
    this.body(Cart.FACE);
  }

  /** The back of the bed, the load standing in it, and the side in front of the load, in the castle's colour. */
  body({ back, front }) {
    this.stamp(back, -back[0].length / 2, -13);
    this.stand();
    this.stamp(front, -front[0].length / 2, -3 - front.length);
  }

  /** A pixel: dx to the right of the middle, y down from the ground. */
  dot(dx, y, colour) {
    this.canvas.put(this.mirrored ? this.x - 1 - dx : this.x + dx, y, colour);
  }

  stamp(rows, left, top) {
    rows.forEach((row, down) => {
      for (let step = 0; step < row.length; step += 1) {
        if (row[step] !== '.') this.dot(left + step, top + down, this.inks[row[step]]);
      }
    });
  }

  /**
   * The load stands on the bed. It is never mirrored: a question mark, and the letters some devices wear, would run
   * backwards. A dark outline keeps it apart from the stones of the road.
   */
  stand(foot = -11) {
    const { rows, inks } = this.load;
    const last = rows.findLastIndex((row) => /[^.]/.test(row));
    const full = (x, y) => Boolean(rows[y] && rows[y][x] && rows[y][x] !== '.');
    const left = this.x - 6;
    for (let y = -1; y <= rows.length; y += 1) {
      for (let x = -1; x <= rows[0].length; x += 1) {
        const near = full(x - 1, y) || full(x + 1, y) || full(x, y - 1) || full(x, y + 1);
        if (full(x, y)) this.canvas.put(left + x, foot - last + y, inks[rows[y][x]]);
        else if (near) this.canvas.put(left + x, foot - last + y, this.inks.o);
      }
    }
  }

  shadow(left, right) {
    for (let y = -1; y <= 2; y += 1) {
      for (let dx = left + 1; dx <= right + 3; dx += 1) {
        if ((y === 2 || y === -1) && (dx < left + 3 || dx > right)) continue;
        this.canvas.shade(this.x + dx, y, 0.34);
      }
    }
  }

  static WHEEL = [
    ['..ooo..', '.oWhvo.', 'oWuhuvo', 'ohhghho', 'owuhuvo', '.owhvo.', '..ooo..'],
    ['..ooo..', '.oWwvo.', 'oWhuhvo', 'owuguvo', 'owhuhvo', '.owvvo.', '..ooo..'],
  ];

  /** A wheel from the side, with its spokes. */
  wheel(middle, step) {
    this.stamp(Cart.WHEEL[step], middle - 3, -6);
  }

  /** A wheel from the front or from behind: only its rim is seen, and stripes run over it. */
  tyre(left, step) {
    for (let y = -7; y <= 0; y += 1) {
      const end = y === -7 || y === 0;
      for (let across = 0; across < 3; across += 1) {
        if (end && across !== 1) continue;
        const mark = end || across !== 1 ? 'o' : ((y + 7 + step) % 2 ? 'W' : 'v');
        this.dot(left + across, y, this.inks[mark]);
      }
    }
  }
}

/** A cart on its way: a window onto the row of its views, which shows the one it is seen by now, and the right step. */
class Ride {
  //: The map puts a cart so that the road under it is at this point of its drawing, in units of the map.
  static ROAD = { x: 10, y: 8 };

  constructor(picture) {
    const { CELL, GROUND, VIEWS } = Cart;
    const size = Canvas.SIZE;
    Object.assign(this, { picture, frame: -1, view: VIEWS[0], boxes: JSON.parse(picture.getAttribute('data-boxes')) });
    this.room = { top: -CELL.tall * size, width: CELL.side * 2 * size, height: (CELL.tall + CELL.under) * size };
    this.at = { x: Ride.ROAD.x, y: Ride.ROAD.y + GROUND * size };
    this.pane = Svg.el('svg', { x: this.at.x - this.room.width / 2, y: this.at.y + this.room.top, width: this.room.width, height: this.room.height }, picture);
    // The picture takes no pointer: under it lies a see-through rectangle the size of what is drawn.
    this.under = Svg.el('rect', { fill: 'transparent' });
    this.turn(0, 0, 0);
  }

  get nodes() {
    return [this.under, this.pane];
  }

  /** Which way the cart goes and how far it has gone. One that stands looks the way it was going. */
  turn(dx, dy, along) {
    if (dx || dy) this.view = Math.abs(dx) >= Math.abs(dy) ? (dx > 0 ? 'right' : 'left') : (dy > 0 ? 'front' : 'back');
    const { VIEWS, STEPS, STRIDE } = Cart;
    const order = VIEWS.indexOf(this.view);
    const frame = order * STEPS + (Math.floor(along / STRIDE) % STEPS);
    if (frame === this.frame) return;
    const { top, width, height } = this.room;
    this.pane.setAttribute('viewBox', `${frame * width} ${top} ${width} ${height}`);
    if (Math.floor(this.frame / STEPS) !== order) this.reach(this.boxes[order]);
    this.frame = frame;
  }

  /** Where the pointer finds the cart now. */
  reach({ left, top, right, foot }) {
    const size = Canvas.SIZE;
    for (const [name, value] of [['x', this.at.x + left * size], ['y', this.at.y + top * size],
                                 ['width', (right - left) * size], ['height', (foot - top) * size]]) this.under.setAttribute(name, value);
  }
}
