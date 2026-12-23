'use strict';

/*
 * The canvas the things of the map are painted on, pixel by pixel.
 *
 * One pixel of it is two units of the map: the very pixel the houses are drawn in. A castle, a road, the square, a stand
 * are each painted on a canvas of their own, and the map lays the picture where the thing stands.
 */

class Canvas {
  //: How many units of the map one pixel takes.
  static SIZE = Look.HOUSE;

  /** A piece of the map, in pixels: a point on it is called by the same numbers as on the whole map. */
  constructor(left, top, right, bottom) {
    this.left = Math.floor(left);
    this.top = Math.floor(top);
    this.width = Math.ceil(right) - this.left;
    this.height = Math.ceil(bottom) - this.top;
    this.image = new ImageData(this.width, this.height);
    this.cells = new Uint32Array(this.image.data.buffer);
  }

  /** The number of the cell under a point; -1 past the canvas's edge. */
  spot(x, y) {
    const [column, row] = [x - this.left, y - this.top];
    return column < 0 || row < 0 || column >= this.width || row >= this.height ? -1 : row * this.width + column;
  }

  put(x, y, colour) {
    const spot = this.spot(x, y);
    if (spot >= 0) this.cells[spot] = Tint.packed(colour);
  }

  /** A shadow: what is painted turns darker, and over nothing it is see-through, with the grass under it. */
  shade(x, y, part = 0.3) {
    const at = this.spot(x, y) * 4;
    if (at < 0) return;
    const data = this.image.data;
    if (!data[at + 3]) {
      data.set([24, 44, 20, Math.round(part * 255)], at);
      return;
    }
    if (data[at + 3] < 255) return;
    for (let step = 0; step < 3; step += 1) data[at + step] *= 1 - part;
  }

  /** A picture made of letters, its upper left corner at the point. A dot in it is nothing. */
  stamp(rows, x, y, inks) {
    rows.forEach((row, down) => {
      for (let step = 0; step < row.length; step += 1) {
        if (row[step] !== '.') this.put(x + step, y + down, inks[row[step]]);
      }
    });
  }

  /** Pixels of another canvas, those `keep` says yes to. */
  take(other, keep) {
    for (let y = this.top; y < this.top + this.height; y += 1) {
      for (let x = this.left; x < this.left + this.width; x += 1) {
        const from = other.spot(x, y);
        if (from >= 0 && keep(x, y)) this.cells[this.spot(x, y)] = other.cells[from];
      }
    }
  }

  /** The same picture with every pixel `times` as large: what the browser then scales down stays sharp. */
  enlarged(times) {
    const large = new Canvas(0, 0, this.width * times, this.height * times);
    for (let spot = 0; spot < large.cells.length; spot += 1) {
      const row = Math.floor(spot / large.width);
      large.cells[spot] = this.cells[Math.floor(row / times) * this.width + Math.floor((spot - row * large.width) / times)];
    }
    return large;
  }

  /** The picture as an address of its own, for an image or a background. */
  get url() {
    const canvas = document.createElement('canvas');
    canvas.width = this.width;
    canvas.height = this.height;
    canvas.getContext('2d').putImageData(this.image, 0, 0);
    return canvas.toDataURL();
  }

  /**
   * The picture laid on the map. It stays square pixels however far one zooms in, and takes no pointer: what is clicked
   * is the thing's own shape under it. Both are said on the node, not in the style sheet, so that the map saved as a
   * picture keeps its pixels too.
   */
  get node() {
    const size = Canvas.SIZE;
    return Svg.el('image', { href: this.url, x: this.left * size, y: this.top * size,
                             width: this.width * size, height: this.height * size,
                             'image-rendering': 'pixelated', 'pointer-events': 'none' });
  }
}

/** Painted pictures, kept by what they were painted from: a castle that stands where it stood is not painted anew. */
class Gallery {
  //: How many pictures are kept. A castle being dragged leaves one for every step of the way.
  static MOST = 400;
  static kept = new Map();

  /** The node of `new Painter(...given)`: a copy, for one node stands in one place only. */
  static picture(Painter, ...given) {
    const key = JSON.stringify([Painter.name, Look.FIELD, ...given]);
    if (!Gallery.kept.has(key)) {
      if (Gallery.kept.size >= Gallery.MOST) Gallery.kept.clear();
      Gallery.kept.set(key, new Painter(...given).node);
    }
    return Gallery.kept.get(key).cloneNode(true);
  }
}

/** Colours: packed for the canvas, and mixed. */
class Tint {
  static known = new Map();

  static packed(colour) {
    let packed = Tint.known.get(colour);
    if (packed === undefined) {
      const [red, green, blue] = Tint.parts(colour);
      packed = ((255 << 24) | (blue << 16) | (green << 8) | red) >>> 0;
      Tint.known.set(colour, packed);
    }
    return packed;
  }

  static parts(colour) {
    return [1, 3, 5].map((at) => parseInt(colour.slice(at, at + 2), 16));
  }

  /** A colour taken towards another: `part` is how much of the other is in it. */
  static mix(one, other, part) {
    const [from, to] = [Tint.parts(one), Tint.parts(other)];
    return `#${from.map((value, at) => Math.round(value + (to[at] - value) * part).toString(16).padStart(2, '0')).join('')}`;
  }
}

/** Chance that comes out the same on every redraw: stones and grass do not jump about. */
class Chance {
  static at(x, y = 0) {
    let mixed = Math.imul(Math.floor(x), 374761393) + Math.imul(Math.floor(y), 668265263);
    mixed = Math.imul(mixed ^ (mixed >>> 13), 1274126177);
    return ((mixed ^ (mixed >>> 16)) >>> 0) / 4294967296;
  }

  /** The smooth kind: points side by side are alike. Patches and uneven edges come of it. */
  static smooth(x, y = 0) {
    const [left, top] = [Math.floor(x), Math.floor(y)];
    const ease = (part) => part * part * (3 - 2 * part);
    const [across, down] = [ease(x - left), ease(y - top)];
    const line = (row) => Chance.at(left, row) + (Chance.at(left + 1, row) - Chance.at(left, row)) * across;
    return line(top) + (line(top + 1) - line(top)) * down;
  }
}
