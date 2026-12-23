'use strict';

/*
 * The stands: ways from the map to the pages and texts beside it. They are all one and the same stand — two posts, a
 * board, a roof, a name on top — and differ by the picture on the board and by the colour of the roof and the board.
 *
 * Here is only the drawing. Where a stand leads, what it says and whether its red flag is up is the page's to say.
 */

class Stand extends Builder {
  //: The colour of the roof and of the board: what tells one stand from the rest from afar.
  static COLOUR = '#4a5f8f';
  //: How far the stand reaches from the middle of its foot: to the sides and up, in pixels.
  static SPAN = { left: 28, right: 28, tall: 52 };
  //: The same for a stand that can raise a flag: the flag stands to the right of the roof.
  static FLAGGED = { left: 28, right: 37, tall: 52 };
  //: How far under the ground line the pointer still finds the stand.
  static UNDER = 3;
  //: From the corner a saved layout keeps to the middle of the stand's foot, in units of the map. The corner is the
  //: upper left one of the sign that stood here before the stands: a layout saved then must hold now.
  static AT = { x: 0, y: 0 };

  //: The board: its edges from the middle of the foot, its height, and how high it hangs above the ground.
  static BOARD = { left: -27, right: 27, tall: 38, foot: 6 };
  //: The sheet on the board: how far under the board's top it starts and above its foot it ends.
  static SHEET = { top: 11, foot: 1 };
  //: A line on the sheet: where the middle of the first is, and how far down the next.
  static LINE = { first: 16, step: 8 };
  //: How many lines the sheet has room for.
  static LINES = 3;
  //: The room of the picture on the board, from the middle of its lowest row, in pixels: what a page shows of its stand.
  static PICTURE = { left: -20, top: -23, right: 21, foot: 1 };
  //: Letters, in units of the map: the name on top and the lines of the sheet.
  static SIZE = { title: 15, line: 14 };

  static WOOD = Builder.ramp('#b98850');
  static BEAM = Builder.ramp('#7a5230');
  static IRON = Builder.ramp('#6f7788');
  static STEEL = Builder.ramp('#aab2bf');
  static ALARM = Builder.ramp('#c8402f');
  static PAPER = { o: '#7a5c34', b: '#f3e6bf', l: '#fffaf0', d: '#d8c592', t: '#8d7a5c' };
  static FIRE = { o: '#e8601c', y: '#ffb52e', w: '#fff3b0' };

  static ICONS = {
    lock: [['..yyy..', '.y...y.', '.y...y.', 'yyyyyyy', 'yyykyyy', 'yyykyyy', 'yyyyyyy'], { y: '#d99a1e', k: '#3b2a14' }],
    arrow: [['...r...', '...rr..', 'rrrrrr.', 'rrrrrrr', 'rrrrrr.', '...rr..', '...r...'], { r: '#c8402f' }],
    open: [['......g', '.....gg', 'g...gg.', 'gg.gg..', '.ggg...', '..g....', '.......'], { g: '#2f8f3c' }],
    unknown: [['.kkkk..', 'kk..kk.', '....kk.', '...kk..', '..kk...', '.......', '..kk...'], { k: '#8a5a1e' }],
  };

  /** Where the stand's foot is when the corner a layout keeps is at this place of the map; in pixels. */
  static foot(at) {
    return { x: Math.round((at.x + this.AT.x) / Canvas.SIZE), y: Math.round((at.y + this.AT.y) / Canvas.SIZE) };
  }

  /** The room the stand takes on the map, down to its feet: a neighbour keeps off it. */
  static ground(at) {
    const { left, right, tall } = this.SPAN;
    const foot = this.foot(at);
    const size = Canvas.SIZE;
    return { x: (foot.x - left) * size, y: (foot.y - tall) * size, width: (left + right + 1) * size, height: tall * size };
  }

  /** The rectangle the pointer finds the stand in. */
  static box(at) {
    const ground = this.ground(at);
    return { ...ground, height: ground.height + Stand.UNDER * Canvas.SIZE };
  }

  /** `foot` is the middle of the stand's foot, in pixels; `state` is what is drawn on it: a red `flag`, `icons` of lines. */
  constructor(foot, state = {}) {
    super();
    Object.assign(this, { x: foot.x, foot: foot.y, state });
    this.ramp = Builder.ramp(this.constructor.COLOUR);
  }

  get node() {
    const { left, right, tall } = this.constructor.SPAN;
    this.canvas = new Canvas(this.x - left - 4, this.foot - tall - 4, this.x + right + 5, this.foot + 5);
    this.draw();
    return this.canvas.node;
  }

  draw() {
    const { x, foot } = this;
    const { left, right, tall, foot: up } = Stand.BOARD;
    const [top, base] = [foot - up - tall, foot - up];
    this.fall(x, foot, 27);
    for (const at of [x + left + 5, x + right - 8]) this.beam(at, base - 2, 4, foot);
    this.plank(x + left, top, x + right, base);
    this.sheet(x + left + 2, top + Stand.SHEET.top, x + right - 2, base - Stand.SHEET.foot);
    (this.state.icons || []).forEach((icon, order) => {
      const [art, inks] = Stand.ICONS[icon];
      this.canvas.stamp(art, x + left + 5, top + Stand.LINE.first - 3 + this.row(order) * Stand.LINE.step, inks);
    });
    this.roof(x, top - 2, 7, 28);
    if (this.state.flag) this.alarm(x + 30, top + 4);
    this.picture(x, base - 2);
  }

  /** The picture on the board; `x` is its middle and `foot` its lowest row. */
  picture() {}

  // --- words ------------------------------------------------------------------------------------
  /** The name on top and the lines of the sheet: letters over the picture, sharp at any zoom. */
  words(title, lines = []) {
    const { left, right, tall, foot } = Stand.BOARD;
    const size = Canvas.SIZE;
    const top = this.foot - foot - tall;
    const start = (this.x + left + 13 + this.indent()) * size;
    return [
      Stand.written((this.x + (left + right) / 2 + 0.5) * size, (top + Stand.SHEET.top / 2 + 1) * size, title, (right - left - 2) * size,
                    { fill: Look.GOLD, 'font-size': Stand.SIZE.title, 'font-weight': 'bold' }),
      ...lines.map((line, order) => Stand.written(
        start, (top + Stand.LINE.first + 0.5 + this.row(order) * Stand.LINE.step) * size, line, this.room(this.row(order)) * size,
        { fill: Look.INK, 'font-size': Stand.SIZE.line, 'font-weight': 'bold', 'text-anchor': 'start' })),
    ];
  }

  /** Words that would run past their room are pressed to fit: the same words are longer in one language than in another. */
  static written(x, y, text, room, attrs) {
    const wide = text.length * attrs['font-size'] * 0.6 > room;
    return Svg.words(x, y, text, wide ? { ...attrs, textLength: room, lengthAdjust: 'spacingAndGlyphs' } : attrs);
  }

  /** The row of the sheet a line stands on. */
  row(order) {
    return order;
  }

  /** How much further than its icon a line starts. */
  indent() {
    return 0;
  }

  /** The room a line has on this row, from its icon to the sheet's edge, in pixels. */
  room() {
    return Stand.BOARD.right - Stand.BOARD.left - 17 - this.indent();
  }

  // --- joinery ----------------------------------------------------------------------------------
  /** A board: dark edges, light along the top, the grain of the wood. */
  plank(left, top, right, foot) {
    for (let y = top; y <= foot; y += 1) {
      for (let x = left; x <= right; x += 1) {
        const edge = x === left || x === right || y === top || y === foot;
        let tone = y === top + 1 ? 4 : 3;
        if (y === foot - 1) tone = 2;
        if (Chance.smooth(x / 5 + top * 3.7, y * 1.7) > 0.74) tone -= 1;
        this.put(x, y, Stand.BEAM, edge ? 0 : tone);
      }
    }
  }

  beam(left, top, wide, foot) {
    for (let y = top; y <= foot; y += 1) {
      for (let step = 0; step < wide; step += 1) {
        const edge = step === 0 || step === wide - 1 || y === top || y === foot;
        this.put(left + step, y, Stand.BEAM, edge ? 0 : (step === 1 ? 4 : 3) - (Chance.at(left + step, y >> 1) > 0.8 ? 1 : 0));
      }
    }
  }

  /** A box with rounded corners, light from the upper left. */
  box(left, top, right, foot, ramp) {
    for (let y = top; y <= foot; y += 1) {
      for (let x = left; x <= right; x += 1) {
        const corner = (x === left || x === right) && (y === top || y === foot);
        if (corner && right - left > 3 && foot - top > 3) continue;
        const edge = x === left || x === right || y === top || y === foot;
        let tone = 3;
        if (y === top + 1) tone = 5;
        else if (x === left + 1) tone = 4;
        else if (y === foot - 1 || x === right - 1) tone = 2;
        this.put(x, y, ramp, edge ? 0 : tone);
      }
    }
  }

  /** The roof slopes towards us: rows of tiles in the stand's colour. */
  roof(middle, eaves, tall, half) {
    for (let row = 0; row < tall; row += 1) {
      const reach = Math.round(half - (tall - 1 - row) * 0.42);
      for (let dx = -reach; dx <= reach; dx += 1) {
        const down = row % 4;
        let tone = down === 0 ? 5 : (down === 3 ? 2 : (down === 1 ? 4 : 3));
        if (Builder.mod(dx + (Math.floor(row / 4) & 1) * 2, 4) === 0 && down) tone -= 1;
        if (dx > reach * 0.55) tone -= 1;
        if (Math.abs(dx) === reach || row === 0) tone = 0;
        this.put(middle + dx, eaves - tall + 1 + row, this.ramp, tone);
      }
    }
    for (let dx = -half; dx <= half; dx += 1) this.put(middle + dx, eaves + 1, this.ramp, 0);
  }

  /** The red flag: what stands here wants a look. */
  alarm(x, foot) {
    this.canvas.stamp(['s......', 'sbll...', 'sbbbll.', 'sbbbbbb', 'sbbdd..', 'sd.....', 's......', 's......', 's......', 's......', 's......'],
                      x, foot - 10, { ...Builder.inks(Stand.ALARM), s: '#3a2a20' });
  }

  /** The sheet under the picture is painted the stand's colour, darker towards its edges. */
  sheet(left, top, right, foot) {
    const [rim, edge, base, lit] = this.ramp;
    const spot = Tint.mix(base, lit, 0.35);
    for (let y = top; y <= foot; y += 1) {
      for (let x = left; x <= right; x += 1) {
        const near = Math.min(x - left, right - x, y - top, foot - y);
        const inside = near > 4 && Chance.smooth(x / 4, y / 4) > 0.66 ? spot : base;
        this.canvas.put(x, y, near === 0 ? rim : (near < 3 ? edge : inside));
      }
    }
  }

  /** A sheet of plain parchment, for a stand with lines to read: small icons would be lost on a coloured one. */
  parchment(left, top, right, foot) {
    const { o, b, d, l } = Stand.PAPER;
    for (let y = top; y <= foot; y += 1) {
      for (let x = left; x <= right; x += 1) {
        const edge = x === left || x === right || y === top || y === foot;
        this.canvas.put(x, y, edge ? o : (y === top + 1 ? l : (y === foot - 1 || x === right - 1 ? d : b)));
      }
    }
  }
}

/** The names the router answers itself: a scroll with names and addresses side by side. */
class NamesStand extends Stand {
  static COLOUR = '#4a66a0';
  static AT = { x: -2, y: 106 };

  picture(x, foot) {
    const { o, b, d, l } = Stand.PAPER;
    const top = foot - 22;
    for (let y = top + 2; y <= foot - 2; y += 1) {
      for (let dx = -15; dx <= 15; dx += 1) this.canvas.put(x + dx, y, Math.abs(dx) === 15 ? o : (dx > 12 ? d : (dx < -12 ? l : b)));
    }
    [[7, 9], [9, 7], [5, 9], [8, 6]].forEach(([name, address], order) => {
      const y = top + 6 + order * 3;
      for (let step = 0; step < name; step += 1) this.canvas.put(x - 12 + step, y, '#9a2f22');
      for (let step = 0; step < address; step += 1) if (step % 3 !== 2) this.canvas.put(x + 2 + step, y, '#2a4c82');
    });
    const [roll, knob] = [Builder.ramp('#d8c592'), Builder.ramp('#a8483a')];
    for (const y of [top, foot - 3]) {
      this.box(x - 17, y, x + 17, y + 3, roll);
      for (const side of [-1, 1]) this.box(x + side * 19 - 1, y, x + side * 19 + 1, y + 3, knob);
    }
  }
}

/** The machines' hardware: an anvil in the glow of the forge, a hammer over it. In Russian hardware is called iron. */
class IronStand extends Stand {
  static COLOUR = '#a5562c';
  static AT = { x: 52, y: 86 };
  static ANVIL = ['....oooooooooooo', '.oooplllllllllbo', 'oplllbbbbbbbbbdo', '.oodddddddddddgo', '...oooddbbddoooo',
                  '.....odbbdo.....', '....oodbbdoo....', '...olbbbbbbdo...', '...oooooooooo...'];
  static HAMMER = ['ooooo........', 'oplbo........', 'olbbooooooooo', 'olbbewwwwwwwo', 'olbdooooooooo', 'ogddo........', 'ooooo........'];

  picture(x, foot) {
    this.glow(x, foot);
    const [left, top] = [x - 10, foot - 11];
    this.canvas.stamp(['.oooooooooooo.', 'oggggggggggggo', 'oooooooooooooo'], left + 1, foot - 2, Builder.inks(Stand.BEAM));
    this.canvas.stamp(IronStand.ANVIL, left, top, Builder.inks(Stand.IRON));
    // A bar just out of the fire lies on the anvil, and sparks fly from under the hammer.
    this.canvas.stamp(['oyyyyyyo', 'yywwwwyy'], left + 5, top - 2, Stand.FIRE);
    this.hammer(x + 4, foot - 19);
  }

  glow(x, foot) {
    for (let y = foot - 23; y <= foot; y += 1) {
      for (let dx = -22; dx <= 22; dx += 1) {
        const far = Math.hypot(dx / 1.7, y - foot + 9);
        if (far < 12) this.put(x + dx, y, this.ramp, far < 5 ? 5 : (far < 9 ? 4 : 3));
      }
    }
  }

  hammer(x, y) {
    this.canvas.stamp(IronStand.HAMMER, x, y - 2, { ...Builder.inks(Stand.IRON), w: Stand.WOOD[3], e: Stand.WOOD[1] });
    for (const [dx, dy] of [[-7, 5], [-4, 1], [-9, 1], [-6, -3], [9, 7], [-2, 6]]) {
      this.canvas.put(x + dx, y + dy, dy & 1 ? '#ffd34d' : '#ff9a2e');
    }
  }
}

/** Docker: shipping containers on a quay, water under them. */
class DockerStand extends Stand {
  static COLOUR = '#2f7f9e';
  //: The sky behind the containers when their picture hangs off the stand.
  static BACK = '#7fc4d8';
  static SPAN = Stand.FLAGGED;
  static AT = { x: 67, y: 135 };
  static PAINT = ['#3f6fb5', '#b5443a', '#e0922a'].map((colour) => Builder.ramp(colour));
  static CRATE = { wide: 18, tall: 11 };

  picture(x, foot) {
    for (let y = foot - 2; y <= foot; y += 1) {
      for (let dx = -24; dx <= 24; dx += 1) this.put(x + dx, y, this.ramp, Builder.mod(dx + y * 3, 7) < 3 ? 5 : 4);
    }
    const [low, high] = [foot - 2, foot - 2 - (DockerStand.CRATE.tall - 2)];
    this.crate(x - 18, low, DockerStand.PAINT[0]);
    this.crate(x + 1, low, DockerStand.PAINT[1]);
    this.crate(x - 8, high, DockerStand.PAINT[2]);
  }

  /** A container: the lid on top, ribs along its side, doors with a bolt at the right end. */
  crate(left, foot, ramp) {
    const { wide, tall } = DockerStand.CRATE;
    for (let y = 0; y < tall; y += 1) {
      for (let x = 0; x < wide; x += 1) {
        const edge = x === 0 || x === wide - 1 || y === 0 || y === tall - 1 || y === 3;
        let tone = x % 3 === 1 ? 4 : (x % 3 === 2 ? 3 : 2);
        if (y < 3) tone = 5 - (x > wide - 7 ? 1 : 0);
        else if (x > wide - 7) tone = x === wide - 6 ? 1 : 3;
        if (y === tall - 2 && y > 3) tone -= 1;
        this.put(left + x, foot - tall + 1 + y, ramp, edge ? (y === 3 && x > 0 && x < wide - 1 ? 1 : 0) : tone);
      }
    }
    for (let y = 5; y < tall - 1; y += 1) this.put(left + wide - 4, foot - tall + 1 + y, ramp, y === tall - 5 ? 5 : 1);
  }
}

/** DSM's own gate on the NAS: a padlock beside the lines that say whom DSM turns away and whom it lets in. */
class GateStand extends Stand {
  static COLOUR = '#a03c56';
  static SPAN = Stand.FLAGGED;
  static AT = { x: 56, y: 84 };
  static LOCK = ['..ooooo..', '.ollbbdo.', '.ol...do.', '.ol...do.', '.ol...do.', 'ooooooooo', 'owyyyyyYo',
                 'oyyyyyyYo', 'oyykkkyYo', 'oyykkkyYo', 'oyyykyyYo', 'oyyykyyYo', 'oYYYYYYYo', 'ooooooooo'];
  static INKS = { ...Builder.inks(Stand.IRON), y: '#f0b52e', Y: '#b97a14', w: '#fff3b0', k: '#24160c' };
  //: How many rows of the sheet the padlock hangs beside, and the room it takes from their lines.
  static BESIDE = { rows: 2, takes: 10 };

  sheet(left, top, right, foot) {
    this.parchment(left, top, right, foot);
  }

  picture(x, foot) {
    this.canvas.stamp(GateStand.LOCK, x + 15, foot - 23, GateStand.INKS);
  }

  /** The lines stand at the foot of the sheet: "open" is always the last and the longest, and the lowest row is all its. */
  row(order) {
    return order + Stand.LINES - this.state.icons.length;
  }

  room(row) {
    return super.room() - (row < GateStand.BESIDE.rows ? GateStand.BESIDE.takes : 0);
  }
}

/**
 * Whom the network talks to outside: every name has an arrow of its own, right, left, right, as a signpost's planks have.
 * An arrow with no name stays blank: when the snapshot holds no connections there is nobody to point at.
 */
class WorldStand extends Stand {
  static COLOUR = '#5f7f2f';
  static AT = { x: 32, y: 84 };
  static ARROW = ['oooooooo...', 'olllllllo..', 'obbbbbbbbo.', 'obbbbbbbbbo', 'obbbbbbbbo.', 'odddddddo..', 'oooooooo...'];

  sheet(left, top, right, foot) {
    this.parchment(left, top, right, foot);
  }

  picture(x) {
    const { left, tall, foot } = Stand.BOARD;
    const top = this.foot - foot - tall;
    for (let order = 0; order < Stand.LINES; order += 1) {
      const art = WorldStand.ARROW.map((row) => (order % 2 ? [...row].reverse().join('') : row));
      this.canvas.stamp(art, x + left + 4, top + Stand.LINE.first - 3 + order * Stand.LINE.step, Builder.inks(Stand.WOOD));
    }
  }

  /** An arrow is wider than an icon. */
  indent() {
    return 3;
  }
}

/** The network as text: an open book. */
class BookStand extends Stand {
  static COLOUR = '#6d4f86';
  static AT = { x: 44, y: 70 };

  picture(x, foot) {
    this.book(x, foot - 5);
  }

  /** Two pages, each with a hump, the cover under them and a ribbon. */
  book(x, foot) {
    const { o, b, d, l, t } = Stand.PAPER;
    const cover = Builder.ramp('#b5443a');
    for (let dx = -18; dx <= 18; dx += 1) {
      const away = Math.abs(dx);
      const lift = Math.round(Math.sin(Math.min(1, away / 17) * Math.PI) * 2.6) - (away < 2 ? 1 : 0);
      const [top, base] = [foot - 14 - lift, foot - lift];
      for (let y = base - 1; y <= base + 2; y += 1) this.put(x + dx, y, cover, away === 18 || y === base + 2 ? 0 : (y === base + 1 ? 2 : 4));
      if (away > 17) continue;
      for (let y = top; y <= base - 1; y += 1) {
        const down = y - top;
        const edge = down === 0 || away === 17 || y === base - 1;
        const line = down > 2 && down % 3 === 0 && down < 13 && away > 3 && away < 15 - (Chance.at(down, dx < 0 ? 1 : 2) > 0.5 ? 3 : 0);
        this.canvas.put(x + dx, y, edge ? o : (line ? t : (away < 2 ? '#a08a5c' : (away < 4 ? d : (down === 1 ? l : b)))));
      }
    }
    this.canvas.stamp(['yY', 'yY', 'yY', 'yY', 'yY', 'yY', 'Y.'], x + 7, foot - 3, { y: '#ffd34d', Y: '#d99a1e' });
  }
}

/** Where a reading agent starts: the robot himself, down to his shoulders. */
class RobotStand extends Stand {
  static COLOUR = '#b98a26';
  static AT = { x: -187, y: -49 };
  static FACE = { k: '#15171d', c: '#4fd3f7', w: '#dffbff', t: '#8b94a3', y: '#ffd34d', Y: '#d99a1e', o: '#6b4410' };

  picture(x, foot) {
    this.box(x - 3, foot - 5, x + 3, foot, Stand.IRON);
    for (let down = 0; down < 3; down += 1) {
      const half = 13 + (down ? 1 : 0);
      for (let dx = -half; dx <= half; dx += 1) this.put(x + dx, foot - 2 + down, Stand.IRON, down === 0 || Math.abs(dx) === half ? 0 : (down === 1 ? 5 : 3));
    }
    this.head(x, foot - 4);
  }

  /** The head, its chin at `foot`: two screens for eyes, a grille for a mouth, a lamp on top. */
  head(x, foot) {
    for (const side of [-1, 1]) this.box(x + side * 12 - 1, foot - 10, x + side * 12 + 1, foot - 5, Stand.IRON);
    this.box(x - 11, foot - 15, x + 11, foot, Stand.STEEL);
    for (const left of [x - 8, x + 3]) this.canvas.stamp(['kkkkkk', 'kcwcck', 'kwccck', 'kcccck', 'kkkkkk'], left, foot - 12, RobotStand.FACE);
    this.canvas.stamp(['kkkkkkkkkkk', 'kwkwkwkwkwk', 'kkkkkkkkkkk'], x - 5, foot - 5, RobotStand.FACE);
    this.canvas.stamp(['.oo.', 'oywo', 'oYyo', '.oo.', '.tk.', '.tk.'], x - 1, foot - 21, RobotStand.FACE);
  }
}
