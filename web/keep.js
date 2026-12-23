'use strict';

/*
 * A knight's castle round a yard: a wall with battlements, a tower at every corner, a gate where the road comes in.
 *
 * It is seen the way the houses and the stands are, a little from above and from the front. So the front and the back
 * wall show their faces and the side walls their tops, and the towers at the back stand behind the board with the name.
 * Roofs, flags and hangings are the subnet's colour: subnets stay apart even when no caption can be read.
 */

class Keep extends Builder {
  //: How tall the front wall is and how thick a side one, in pixels.
  static WALL = 17;
  static SIDE = 9;
  //: How tall the towers are: at the back they look out from behind the board with the name; at the front they are as
  //: tall as the road through a side gate leaves them room to be.
  static BACK = 36;
  static FRONT = { least: 18, most: 33 };
  //: How far the walls and the towers reach past the yard, in units of the map: to the sides and below, and above.
  static AROUND = { side: 16, top: Keep.BACK * Canvas.SIZE };

  /** `box` is the yard and `gate` where the road comes in — {side, at, wide} — in units of the map; none is no road. */
  constructor({ box, gate, colour }) {
    super();
    const pixel = (value) => Math.round(value / Canvas.SIZE);
    this.left = pixel(box.x);
    this.right = pixel(box.x + box.width);
    this.top = pixel(box.y);
    this.foot = pixel(box.y + box.height);
    this.gate = gate && { side: gate.side, at: pixel(gate.at), half: Math.round(gate.wide / Canvas.SIZE / 2) };
    this.colour = Builder.ramp(colour);
    this.canvas = new Canvas(this.left - 16, this.top - 46, this.right + 18, this.foot + 16);
  }

  get node() {
    const [back, front] = [this.top + 9, this.foot + 3];
    const [west, east] = [this.left + 2, this.right - 3];
    this.ground(back, front);
    this.front(this.left, this.right, back, 'top');
    this.tower(west, back + 1, Keep.BACK);
    this.tower(east, back + 1, Keep.BACK);
    this.sides(back, front);
    this.front(this.left, this.right, front, 'foot');
    const tall = this.room();
    this.tower(west, front + 2, tall);
    this.tower(east, front + 2, tall);
    return this.canvas.node;
  }

  /** The yard's ground, and the shadows of the back and the left wall on it. */
  ground(back, front) {
    for (let y = back - 2; y < front; y += 1) {
      for (let x = this.left + 3; x < this.right - 3; x += 1) this.canvas.put(x, y, Look.YARD);
    }
    for (let x = this.left + 3; x < this.right - 3; x += 1) {
      for (let y = back; y < back + 2; y += 1) this.canvas.shade(x, y, 0.22);
    }
    for (let y = back + 2; y < front; y += 1) {
      for (let x = this.left + Keep.SIDE - 1; x < this.left + Keep.SIDE + 1; x += 1) this.canvas.shade(x, y, 0.22);
    }
  }

  /** How tall a front tower may be: a taller one would hide the road through a side gate. */
  room() {
    const { least, most } = Keep.FRONT;
    const gate = this.gate;
    if (!gate || gate.side === 'top' || gate.side === 'foot') return most;
    return Math.max(least, Math.min(most, this.foot + 5 - (gate.at + gate.half) + 1));
  }

  /** The front or the back wall; the gate in it is a gatehouse. */
  front(from, to, foot, side) {
    this.wall(from, to, foot);
    for (let x = from + 2; x < to + 3; x += 1) {
      for (let y = foot; y < foot + (side === 'foot' ? 3 : 0); y += 1) this.canvas.shade(x, y, 0.3);
    }
    if (this.gate && this.gate.side === side) this.gatehouse(this.gate.at, side === 'foot' ? foot + 4 : foot);
    else if (side === 'foot') this.hangings((from + to) / 2, foot);
  }

  //: A merlon and the gap after it: repeated along the whole wall.
  static TOOTH = ['oooooo..', 'oppplo..', 'olbbdo..', 'olbbdo..', 'olbbdooo', 'pppppppp', 'gggggggg'];

  wall(from, to, foot) {
    const top = foot - Keep.WALL;
    const inks = Builder.inks(this.stone);
    for (let x = from; x < to; x += 1) {
      const step = Builder.mod(x - from, Keep.TOOTH[0].length);
      Keep.TOOTH.forEach((row, down) => {
        if (row[step] !== '.') this.canvas.put(x, top + down, inks[row[step]]);
      });
      for (let y = top + Keep.TOOTH.length; y < foot; y += 1) {
        this.put(x, y, this.stone, y === foot - 1 ? 0 : Builder.masonry(x, foot - 1 - y));
      }
    }
  }

  static HANGING = ['ooooooo', 'olbbbdo', 'olbpbdo', 'olpppdo', 'olbpbdo', 'olbbbdo', 'olbbbdo', 'olbobdo', 'ooo.ooo'];

  /** Hangings on the front wall, in the subnet's colour. */
  hangings(middle, foot) {
    for (const shift of [-26, 0, 26]) {
      this.canvas.stamp(Keep.HANGING, Math.round(middle) + shift - 3, foot - 11, Builder.inks(this.colour));
    }
  }

  /** The side walls from above; where the road comes in there is a passage with planks and two turrets. */
  sides(back, front) {
    for (const [side, from] of [['left', this.left - 1], ['right', this.right - Keep.SIDE + 1]]) {
      const gate = this.gate && this.gate.side === side ? this.gate : null;
      const parts = gate ? [[back, gate.at - gate.half], [gate.at + gate.half, front]] : [[back, front]];
      for (const [top, foot] of parts) this.side(from, top, foot, side);
      if (gate) this.passage(from, gate, back, front);
    }
  }

  //: A side wall from above, its outer side to the left: merlons, the walk along them, the inner edge.
  static WALK = ['oooodllpo', 'opplgllpo', 'oplbgllpo', 'obbdgllpo', 'ooooglbpo', 'obbdlllpo', 'obbdlllpo', 'obbdlbbpo'];

  side(from, top, foot, side) {
    const inks = Builder.inks(this.stone);
    for (let y = top; y < foot; y += 1) {
      const row = Keep.WALK[(y - top) % 8];
      this.canvas.stamp([side === 'left' ? row : [...row].reverse().join('')], from, y, inks);
      if (side === 'right') for (let x = from + Keep.SIDE; x < from + Keep.SIDE + 3; x += 1) this.canvas.shade(x, y, 0.3);
    }
  }

  static PLANK = ['#3b2413', '#c08a50', '#a26f3c', '#8a5a2e'];

  /** The way through a side wall: planks across the road and a turret on either side. */
  passage(from, gate, back, front) {
    const [top, foot] = [gate.at - gate.half, gate.at + gate.half];
    for (let x = from - 3; x < from + Keep.SIDE + 2; x += 1) {
      for (let y = top; y < foot; y += 1) {
        const edge = y === top || y === foot - 1;
        this.canvas.put(x, y, Keep.PLANK[edge ? 0 : Builder.mod(x - from, 4)]);
      }
    }
    // A turret stands only where the wall leaves it room: next to a corner tower there is none.
    const middle = from + (Keep.SIDE - 1) / 2;
    if (top - back > 13) this.turret(middle, top + 1, 17);
    if (front + 2 - this.room() - foot > 13) this.turret(middle, foot + 16, 17);
  }

  /** A corner tower: a round drum of stone and a pointed roof with a flag. */
  tower(x, foot, tall) {
    const roof = Math.min(14, Math.round(tall * 0.45));
    this.drum(x, foot, tall - roof, 7);
    this.cone(x, foot - tall + roof, roof, 9);
    this.flag(x, foot - tall - 6);
  }

  turret(x, foot, tall) {
    this.drum(x, foot, tall - 8, 5);
    this.cone(x, foot - tall + 8, 8, 6);
  }

  /** The gatehouse: an arch with its grille raised, between two turrets. */
  gatehouse(middle, foot) {
    const half = this.gate.half;
    const tall = 14;
    for (let dx = -half - 2; dx <= half + 2; dx += 1) {
      for (let up = 0; up < tall + 4; up += 1) {
        const y = foot - 1 - up;
        const arch = up < tall - Math.round((dx / half) ** 4 * 4) && Math.abs(dx) <= half;
        if (!arch) this.put(middle + dx, y, this.stone, up >= tall + 2 ? (up === tall + 3 ? 0 : 5) : Builder.masonry(middle + dx, up));
        else if (up > tall - 6 && Builder.mod(dx, 3) === 0) this.put(middle + dx, y, this.stone, 2);
        else this.canvas.put(middle + dx, y, up < 4 ? '#7d6a4c' : '#1c1622');
      }
    }
    this.turret(middle - half - 5, foot + 1, 21);
    this.turret(middle + half + 5, foot + 1, 21);
  }
}
