'use strict';

/*
 * Where the roads run: right angles only, one road per castle, bridges where roads cross.
 *
 * Every pair of castles talks through the router's square, so a castle needs exactly one road —
 * what may pass along it is written on the signs, not drawn as a separate road per pair.
 *
 * No drawing here and nothing from the page — just points. That way the promise «roads do not
 * cross» is a thing the tests can check without a browser.
 */

class Corridor {
  /** The one road between a castle and the router's square: right angles only. */
  constructor(castle, town) {
    this.castle = castle;
    this.town = town;
    //: Every road of this castle: they share one road to the square, and differ by sign.
    this.ways = [];
    const away = { x: castle.place.x - town.x, y: castle.place.y - town.y };
    this.flat = Math.abs(away.x) >= Math.abs(away.y);
    this.side = (this.flat ? Math.sign(away.x) : Math.sign(away.y)) || 1;
    //: Where the road comes into the square: gates() places it once it has counted that side's neighbours.
    this.townSize = Corridor.TOWN;
    this.along = 0;
    //: How far the road's turn is moved from the middle of its way towards the castle: see part().
    this.bend = 0;
  }

  static WIDE = 24;
  static GAP = 26;
  //: How far apart two roads run side by side, and how near its castle a road may still turn.
  static APART = 32;
  static NEAR = 30;
  //: The stretch of a side its roads share: the least it is, and the most it grows to when they crowd.
  static STRETCH = { width: 120, height: 96, most: 340 };
  //: The router's square reaches this far past that stretch on every side, and is never smaller than this: the Guardian,
  //: the board with the router's name and the carts' way round them both need the room.
  static BEYOND = 16;
  static TOWN = { width: 152, height: 232 };

  add(road, way) {
    this.ways.push({ road, way });
  }

  get width() {
    return Corridor.WIDE;
  }

  /**
   * Where the roads come into the router's square: every corridor has a place of its own. The size of the square.
   *
   * Otherwise two corridors would enter at one point and merge. When one side gets crowded the square grows: a busy
   * crossroads ought to look big.
   */
  static gates(corridors) {
    const walls = { flat: [[], []], upright: [[], []] };
    for (const corridor of corridors) {
      walls[corridor.flat ? 'flat' : 'upright'][corridor.side > 0 ? 0 : 1].push(corridor);
    }
    const need = (side) => side.reduce((sum, corridor) => sum + corridor.width + Corridor.GAP, 0);
    const least = Corridor.STRETCH;
    const stretch = {
      width: Math.min(least.most, Math.max(least.width, ...walls.upright.map(need))),
      height: Math.min(least.most, Math.max(least.height, ...walls.flat.map(need))),
    };
    const grown = (side) => Math.max(stretch[side] + Corridor.BEYOND * 2, Corridor.TOWN[side]);
    const size = { width: grown('width'), height: grown('height') };
    for (const [kind, sides] of Object.entries(walls)) {
      for (const side of sides) {
        const room = kind === 'flat' ? stretch.height : stretch.width;
        side.sort((one, other) => (kind === 'flat'
          ? one.castle.place.y - other.castle.place.y : one.castle.place.x - other.castle.place.x));
        let edge = -room / 2;
        for (const corridor of side) {
          const step = (room - Corridor.GAP) / side.length;
          corridor.along = edge + step / 2 + Corridor.GAP / 2;
          corridor.townSize = size;
          edge += step;
        }
        Corridor.part(side);
      }
    }
    return size;
  }

  /**
   * Roads of one side that would run along one line are parted: castles that stand one under another turn their roads at
   * the same place. The farther castle's road keeps its turn, the nearer one's turns sooner — the other way round the two
   * would cross.
   */
  static part(side) {
    const far = (corridor) => {
      const { from, to } = corridor.turn;
      return Math.abs(to - from);
    };
    const parted = [];
    for (const corridor of [...side].sort((one, other) => far(other) - far(one))) {
      const most = Math.max(0, corridor.turn.room / 2 - Corridor.NEAR);
      while (corridor.bend < most && parted.some((other) => corridor.besides(other))) {
        corridor.bend = Math.min(most, corridor.bend + Corridor.APART);
      }
      parted.push(corridor);
    }
  }

  /** The stretch of the road between its two corners: where it runs, from where to where, and the room it turns in. */
  get turn() {
    const [gate, corner, next, townGate] = this.spine;
    const [across, down] = this.flat ? ['x', 'y'] : ['y', 'x'];
    return { at: corner[across], from: corner[down], to: next[down], room: Math.abs(gate[across] - townGate[across]) };
  }

  /** Whether the two roads run along one line for a while. */
  besides(other) {
    const [mine, its] = [this.turn, other.turn];
    return Math.abs(mine.at - its.at) < Corridor.WIDE
      && Math.max(Math.min(mine.from, mine.to), Math.min(its.from, its.to))
        < Math.min(Math.max(mine.from, mine.to), Math.max(its.from, its.to));
  }

  /** The middle of the corridor: what bridges are measured against. */
  get spine() {
    return this.path(0);
  }

  path(shift) {
    const box = this.castle.box;
    const half = { x: this.townSize.width / 2, y: this.townSize.height / 2 };
    if (this.flat) {
      const gate = { x: this.side > 0 ? box.x : box.x + box.width, y: this.castle.place.y + shift };
      const townGate = { x: this.town.x + half.x * this.side, y: this.town.y + this.along + shift };
      const turn = (gate.x + townGate.x) / 2 + this.bend * this.side + shift;
      return [gate, { x: turn, y: gate.y }, { x: turn, y: townGate.y }, townGate];
    }
    const gate = { x: this.castle.place.x + shift, y: this.side > 0 ? box.y : box.y + box.height };
    const townGate = { x: this.town.x + this.along + shift, y: this.town.y + half.y * this.side };
    const turn = (gate.y + townGate.y) / 2 + this.bend * this.side + shift;
    return [gate, { x: gate.x, y: turn }, { x: townGate.x, y: turn }, townGate];
  }

  static line(points) {
    return points.map((point, order) => `${order ? 'L' : 'M'} ${point.x} ${point.y}`).join(' ');
  }

}

class Bridges {
  /**
   * Where lanes of different corridors cross, road does not merge into road: one goes over.
   *
   * It is worked out from the lanes themselves, not the centre line: a corridor is wider than
   * its middle, and it is usually the edges that cross. Crossings close together gather into
   * one bridge — otherwise six little bridges would sprout at a single junction.
   */
  static find(corridors) {
    const ways = corridors.map((corridor, order) => ({ order, points: corridor.spine }));
    const hits = [];
    for (const upper of ways) {
      for (const lower of ways) {
        if (lower.order >= upper.order) continue;
        for (const over of Bridges.segments(upper.points)) {
          for (const under of Bridges.segments(lower.points)) {
            const at = Bridges.cross(over, under);
            if (at) hits.push({ over: upper.order, flat: over.flat, at });
          }
        }
      }
    }
    return Bridges.together(hits);
  }

  static NEAR = 80;

  static together(hits) {
    const marks = [];
    for (const hit of hits) {
      const near = marks.find((mark) => mark.over === hit.over && mark.flat === hit.flat
        && hit.at.x >= mark.from.x - Bridges.NEAR && hit.at.x <= mark.to.x + Bridges.NEAR
        && hit.at.y >= mark.from.y - Bridges.NEAR && hit.at.y <= mark.to.y + Bridges.NEAR);
      if (!near) {
        marks.push({ over: hit.over, flat: hit.flat, from: { ...hit.at }, to: { ...hit.at } });
        continue;
      }
      near.from = { x: Math.min(near.from.x, hit.at.x), y: Math.min(near.from.y, hit.at.y) };
      near.to = { x: Math.max(near.to.x, hit.at.x), y: Math.max(near.to.y, hit.at.y) };
    }
    return marks;
  }

  static segments(points) {
    const found = [];
    for (let step = 0; step + 1 < points.length; step += 1) {
      const from = points[step];
      const to = points[step + 1];
      if (from.x === to.x && from.y === to.y) continue;
      found.push({ from, to, flat: from.y === to.y });
    }
    return found;
  }

  static cross(one, other) {
    if (one.flat === other.flat) return null;
    const flat = one.flat ? one : other;
    const upright = one.flat ? other : one;
    const between = (value, from, to) => value > Math.min(from, to) && value < Math.max(from, to);
    if (!between(upright.from.x, flat.from.x, flat.to.x)) return null;
    if (!between(flat.from.y, upright.from.y, upright.to.y)) return null;
    return { x: upright.from.x, y: flat.from.y };
  }

  /** The bridge deck: it covers the whole crossing, with room to spare for the lanes. */
  static MARGIN = 15;

  static deck(mark) {
    return {
      x: mark.from.x - Bridges.MARGIN,
      y: mark.from.y - Bridges.MARGIN,
      width: mark.to.x - mark.from.x + Bridges.MARGIN * 2,
      height: mark.to.y - mark.from.y + Bridges.MARGIN * 2,
      flat: mark.flat,
    };
  }
}

/** What room is left on the island: every thing that stands there takes its rectangle, and the next finds a free one. */
class Room {
  /** `land` is the rectangle nothing may leave; `taken` are those taken already. */
  constructor(land, taken = []) {
    this.land = land;
    this.taken = [...taken];
  }

  /** Whether a rectangle lies on the land and on nothing that stands there. Side by side is not one on another. */
  free(box) {
    const near = 0.01;
    const past = (one, other, at, size) => one[at] + one[size] - near > other[at];
    const { land } = this;
    return !['x', 'y'].some((at) => box[at] + near < land[at])
      && !past(box, { x: land.x + land.width }, 'x', 'width') && !past(box, { y: land.y + land.height }, 'y', 'height')
      && !this.taken.some((one) => past(box, one, 'x', 'width') && past(one, box, 'x', 'width')
        && past(box, one, 'y', 'height') && past(one, box, 'y', 'height'));
  }

  /** Takes the free place nearest to a rectangle, and says which it is. */
  settle(box) {
    const spot = this.free(box) ? box : this.nearest(box);
    this.taken.push(spot);
    return spot;
  }

  /** A rectangle moved onto the land, whatever stands there. */
  ashore(box) {
    const { land } = this;
    const keep = (at, size) => Math.max(land[at], Math.min(box[at], land[at] + land[size] - box[size]));
    return { ...box, x: keep('x', 'width'), y: keep('y', 'height') };
  }

  /**
   * The nearest free place always leans on something: on what stands there already, or on the shore. On an island with no
   * room left it is over somebody else, but still ashore: two things one over another can be dragged apart.
   */
  nearest(box) {
    const { land } = this;
    const leans = (at, size) => [box[at], land[at], land[at] + land[size] - box[size],
                                 ...this.taken.flatMap((one) => [one[at] - box[size], one[at] + one[size]])];
    let best = this.ashore(box);
    let least = Infinity;
    for (const x of leans('x', 'width')) {
      for (const y of leans('y', 'height')) {
        const spot = { ...box, x, y };
        const away = Math.hypot(x - box.x, y - box.y);
        if (away < least && this.free(spot)) {
          best = spot;
          least = away;
        }
      }
    }
    return best;
  }
}

if (typeof module === 'object' && module.exports) module.exports = { Corridor, Bridges, Room };
