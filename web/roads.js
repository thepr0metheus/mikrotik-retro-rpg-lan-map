'use strict';

/*
 * The roads: cobbles between two kerbs, along a smooth line. Where a road runs is worked out in geometry.js, at right
 * angles; here its corners are rounded and it is painted.
 */

/** The line of a road with its corners rounded, in pixels of the canvas. */
class Track {
  //: The radius of a corner. A road with no room for one turns as tight as its shorter side allows.
  static ROUND = 13;

  constructor(points) {
    const at = Track.straight(points.map((point) => ({ x: point.x / Canvas.SIZE, y: point.y / Canvas.SIZE })));
    this.parts = [];
    this.length = 0;
    let from = at[0];
    for (let order = 1; order < at.length; order += 1) {
      const corner = at[order];
      const next = at[order + 1];
      const into = Track.way(at[order - 1], corner);
      if (!next) {
        this.line(from, corner);
        break;
      }
      const out = Track.way(corner, next);
      const round = Math.min(Track.ROUND, into.length / 2, out.length / 2);
      this.line(from, { x: corner.x - into.x * round, y: corner.y - into.y * round });
      this.arc(corner, into, out, round);
      from = { x: corner.x + out.x * round, y: corner.y + out.y * round };
    }
  }

  static way(from, to) {
    const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
    return { x: (to.x - from.x) / length, y: (to.y - from.y) / length, length };
  }

  /** Steps shorter than a pixel and a half are dropped: a road that is all but straight ought to be straight. */
  static straight(points) {
    const kept = [points[0]];
    for (let order = 1; order < points.length; order += 1) {
      const last = kept[kept.length - 1];
      if (Math.hypot(points[order].x - last.x, points[order].y - last.y) > 1.5) kept.push(points[order]);
    }
    return kept.filter((point, order) => {
      const [before, after] = [kept[order - 1], kept[order + 1]];
      if (!before || !after) return true;
      const [into, out] = [Track.way(before, point), Track.way(point, after)];
      return Math.abs(into.x * out.y - into.y * out.x) > 0.5;
    });
  }

  line(from, to) {
    const way = Track.way(from, to);
    // One corner right after another: there is no straight between them.
    if (Math.hypot(to.x - from.x, to.y - from.y) < 0.05) return;
    const start = this.length;
    this.length += way.length;
    this.parts.push({
      length: way.length, start,
      box: [Math.min(from.x, to.x), Math.min(from.y, to.y), Math.max(from.x, to.x), Math.max(from.y, to.y)],
      near: (x, y) => {
        const along = (x - from.x) * way.x + (y - from.y) * way.y;
        if (along < 0 || along > way.length) return null;
        return { u: start + along, v: (x - from.x) * way.y - (y - from.y) * way.x, tx: way.x, ty: way.y };
      },
      at: (along) => ({ x: from.x + way.x * along, y: from.y + way.y * along, tx: way.x, ty: way.y }),
    });
  }

  arc(corner, into, out, round) {
    const middle = { x: corner.x + (out.x - into.x) * round, y: corner.y + (out.y - into.y) * round };
    const turn = Math.sign(into.x * out.y - into.y * out.x);
    const from = Math.atan2(-out.y, -out.x);
    const start = this.length;
    const length = (round * Math.PI) / 2;
    this.length += length;
    const tangent = (angle) => ({ tx: -Math.sin(angle) * turn, ty: Math.cos(angle) * turn });
    this.parts.push({
      length, start,
      box: [Math.min(corner.x, middle.x), Math.min(corner.y, middle.y), Math.max(corner.x, middle.x), Math.max(corner.y, middle.y)],
      near: (x, y) => {
        const angle = Math.atan2(y - middle.y, x - middle.x);
        const swept = (((angle - from) * turn) % (Math.PI * 2) + Math.PI * 2) % (Math.PI * 2);
        if (swept > Math.PI / 2 + 0.001) return null;
        const far = Math.hypot(x - middle.x, y - middle.y);
        return { u: start + swept * round, v: (round - far) * -turn, ...tangent(angle) };
      },
      at: (along) => {
        const angle = from + (along / round) * turn;
        return { x: middle.x + Math.cos(angle) * round, y: middle.y + Math.sin(angle) * round, ...tangent(angle) };
      },
    });
  }

  /** The rectangle around the road, `edge` pixels wider on every side. */
  box(edge) {
    const all = this.parts.map((part) => part.box);
    return [Math.floor(Math.min(...all.map((box) => box[0]))) - edge, Math.floor(Math.min(...all.map((box) => box[1]))) - edge,
            Math.ceil(Math.max(...all.map((box) => box[2]))) + edge, Math.ceil(Math.max(...all.map((box) => box[3]))) + edge];
  }

  /** How far along the road the place nearest to a point is. */
  nearest(x, y) {
    let best = { far: Infinity, along: 0 };
    for (let along = 0; along <= this.length; along += 1) {
      const at = this.at(along);
      const far = Math.hypot(at.x - x, at.y - y);
      if (far < best.far) best = { far, along };
    }
    return best.along;
  }

  /** The point of the road this far from its start, and which way the road goes there. */
  at(along) {
    const part = this.parts.find((one) => along <= one.start + one.length) || this.parts[this.parts.length - 1];
    return part.at(Math.max(0, along - part.start));
  }

  /**
   * Every pixel no farther than `half` from the middle of the road: u is how far along the road it lies, v how far off
   * its middle, nx and ny the way from the middle to it. By that way one knows which side is up and which is down.
   */
  each(half, visit) {
    const edge = Math.ceil(half) + 1;
    const [left, top, right, bottom] = this.box(edge);
    const [width, height] = [right - left, bottom - top];
    const best = new Array(width * height);
    for (const part of this.parts) {
      for (let y = Math.floor(part.box[1]) - edge; y < part.box[3] + edge; y += 1) {
        for (let x = Math.floor(part.box[0]) - edge; x < part.box[2] + edge; x += 1) {
          const spot = part.near(x + 0.5, y + 0.5);
          if (!spot || Math.abs(spot.v) > half) continue;
          const index = (y - top) * width + (x - left);
          if (index < 0 || (best[index] && Math.abs(best[index].v) <= Math.abs(spot.v))) continue;
          best[index] = spot;
        }
      }
    }
    best.forEach((spot, index) => {
      const side = Math.sign(spot.v) || 1;
      visit({ x: left + (index % width), y: top + Math.floor(index / width), u: spot.u, v: spot.v,
              nx: spot.ty * side, ny: -spot.tx * side, tx: spot.tx, ty: spot.ty });
    });
  }

  /** The same line as short straight steps, in units of the map: the carts ride along it. */
  get steps() {
    const points = [];
    for (let along = 0; along < this.length; along += 2) points.push(this.at(along));
    points.push(this.at(this.length));
    return points.map((point) => ({ x: point.x * Canvas.SIZE, y: point.y * Canvas.SIZE }));
  }
}

/** A cobbled road: light round stones in rows and a kerb along both edges. */
class Road {
  //: How much wider a road is painted than Look.lane() asks: at the plain width a stone has no room.
  static WIDER = 1.3;
  static STONE = [['#c6b99f', '#e3d8bf', '#a3967d'], ['#bcae93', '#d8ccb2', '#998b72'], ['#cfc0a0', '#ebdfc2', '#ab9c7c'],
                  ['#b9b0a2', '#d6cec0', '#968d80']];
  static SEAM = '#7f705b';
  static KERB = { rim: '#5a4c3b', lit: '#eee4cc', base: '#d3c7ad' };
  //: The rails of a bridge.
  static RAIL = { rim: '#4a3f33', lit: '#f6efdc', base: '#d3c7ad', dark: '#94876f' };
  //: Half the length of a bridge, in pixels: the lower road's width, and the posts on either side of it.
  static SPAN = 13;

  /** How wide a road is painted, in units of the map. */
  static wide(size) {
    return size * Road.WIDER;
  }

  /** `points` and `size` are in units of the map; `crossings` are the places another road passes under this one. */
  constructor(points, size, dead, crossings = []) {
    this.track = new Track(points);
    this.half = Road.wide(size) / Canvas.SIZE / 2;
    //: A narrow road has no room for a kerb of its own.
    this.kerbed = size >= Look.PLAIN;
    this.dead = dead;
    this.bridges = crossings.map(({ from, to }) => ({
      at: this.track.nearest((from.x + to.x) / 2 / Canvas.SIZE, (from.y + to.y) / 2 / Canvas.SIZE),
      reach: Road.SPAN + (Math.abs(to.x - from.x) + Math.abs(to.y - from.y)) / 2 / Canvas.SIZE,
    }));
  }

  get node() {
    this.canvas = new Canvas(...this.track.box(Math.ceil(this.half) + 9));
    this.track.each(this.half + 8, (spot) => {
      const bridge = this.bridge(spot.u);
      if (bridge) {
        this.span(spot, bridge);
        return;
      }
      const inside = this.half - Math.abs(spot.v);
      const colour = this.pixel(spot, inside);
      if (colour) this.canvas.put(spot.x, spot.y, colour);
      if (this.dead && inside > -1) this.overgrow(spot);
    });
    this.fringe();
    return this.canvas.node;
  }

  /** The colour of a pixel `inside` pixels from the road's edge; null where the road has ended. */
  pixel(spot, inside) {
    if (inside < -1) return null;
    if (inside < 0) return Grass.INKS.deep;
    if (inside < 1) return Road.KERB.rim;
    if (this.kerbed && inside < 2.6) {
      if (Math.floor(spot.u) % 7 === 0) return Road.SEAM;
      return Road.light(spot) > 0 ? Road.KERB.lit : Road.KERB.base;
    }
    if (this.kerbed && inside < 3.4) return Road.SEAM;
    const cell = Road.cell(spot.u, spot.v);
    if (cell.seam < 0.7 || cell.far > 2.7) return Road.SEAM;
    const [base, lit, dark] = Road.STONE[Math.floor(cell.tone * Road.STONE.length)];
    const [du, dv] = [spot.u - cell.u, spot.v - cell.v];
    // How far off the stone's middle, by the axes of the map: a stone is light at its top whichever way the road goes.
    const rise = -((du * spot.tx + dv * spot.ty) * 0.5 + (du * spot.ty - dv * spot.tx) * 0.9);
    return rise > 0.8 ? lit : (rise < -1 ? dark : base);
  }

  /** Light from the upper left: 1 is the edge turned to it, -1 the edge in the shade. */
  static light(spot) {
    return -(spot.nx * 0.45 + spot.ny * 0.9);
  }

  /** The stone a pixel fell on — the nearest one — and how far it is to the seam. */
  static cell(u, v, long = 4.8, across = 4.1, seed = 17) {
    let first = { far: Infinity };
    let second = Infinity;
    const [column, row] = [Math.floor(u / long), Math.floor(v / across)];
    for (let down = row - 1; down <= row + 1; down += 1) {
      for (let along = column - 1; along <= column + 1; along += 1) {
        const middle = { u: (along + 0.5 + (Chance.at(along + seed, down) - 0.5) * 0.5 + (down & 1) * 0.5) * long,
                         v: (down + 0.5 + (Chance.at(along, down + seed) - 0.5) * 0.4) * across };
        const far = Math.hypot((u - middle.u) / long, (v - middle.v) / across) * Math.min(long, across);
        if (far < first.far) {
          second = first.far;
          first = { far, ...middle, tone: Chance.at(along * 3 + seed, down * 5) };
        } else if (far < second) {
          second = far;
        }
      }
    }
    return { ...first, seam: second - first.far };
  }

  /** A road whose rules never fired is overgrown in patches: through them one still sees the stones. */
  overgrow(spot) {
    const thick = Chance.smooth(spot.x / 5 + 40, spot.y / 4.5) * 0.8 + Chance.at(spot.x, spot.y) * 0.2;
    if (thick < 0.46) return;
    const { base, dark, lit } = Grass.INKS;
    this.canvas.put(spot.x, spot.y, thick < 0.52 ? dark : (Chance.at(spot.x + 7, spot.y) > 0.9 ? lit : base));
  }

  /** Grass along the edges: the tufts stand on the grass and reach over the road with their tips. */
  fringe(every = 9) {
    for (const side of [-1, 1]) {
      let number = side * 1000;
      for (let along = 6; along < this.track.length - 5; along += every * (0.6 + Chance.at(number, 3) * 1.1)) {
        number += 1;
        const at = this.track.at(along);
        const far = this.half + 0.5 + Chance.at(number, 1) * 2;
        const [x, y] = [at.x + at.ty * side * far, at.y - at.tx * side * far];
        if (!Grass.at(x, y) || this.bridge(along)) continue;
        Grass.tuft(this.canvas, x, y, number);
      }
    }
  }

  bridge(along) {
    return this.bridges.find((one) => Math.abs(along - one.at) <= one.reach);
  }

  /**
   * A bridge: roads cross and do not merge. Its deck is the upper road itself; along its edges run stone rails with a
   * post at each end, and under them lies their shadow on the road below.
   */
  span(spot, bridge) {
    const { rim, lit, base, dark } = Road.RAIL;
    const out = Math.abs(spot.v) - this.half;
    const end = bridge.reach - Math.abs(spot.u - bridge.at);
    if (out < 0) {
      this.canvas.put(spot.x, spot.y, this.pixel(spot, -out));
      return;
    }
    // The posts at the ends are a pixel thicker than the rails.
    const thick = end < 4 ? 5 : 4;
    if (out < thick) {
      const edge = out < 1 || out >= thick - 1 || end < 1;
      const joint = end >= 4 && Math.floor(spot.u) % 5 === 0;
      this.canvas.put(spot.x, spot.y, edge ? rim : (joint ? dark : (out < 2 || end < 4 ? lit : base)));
    } else if (spot.nx * 0.5 + spot.ny > 0.2 && out < thick + 3) {
      this.canvas.shade(spot.x, spot.y, 0.36);
    }
  }
}
