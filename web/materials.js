'use strict';

/*
 * What the site round the map is made of: wood, parchment, a frame with iron corners, the walls of shipping containers.
 *
 * The brushes that paint the map paint these as well, and the style sheet takes them by name: var(--art-wood), var(--art-sheet),
 * var(--art-frame). A picture is painted for the day and for the night, and the theme picks one.
 */

class Material {
  //: How many times a pixel is enlarged before the browser scales the picture to the screen: it finds nothing to blur.
  static GRAIN = 4;

  static BEAM = '#7a5230';
  static IRON = '#6f7788';
  static WATER = '#4f97b0';
  //: What the containers on the quay are painted, and the rust of those that stand idle.
  static PAINTS = ['#3f6fb5', '#b5443a', '#c98420', '#2f7f9e', '#5f8a3a'];
  static RUST = '#8d8a84';

  //: Day and night: the parchment, the paper and their edge; the bar's wood, darker than the stands' for the small golden
  //: letters on it; the planks under larger letters; and how much darker the rest gets. The colours are the style sheet's own,
  //: --board and the others; tests/test_colours.py holds the two to one another.
  static TIMES = {
    ':root': { board: '#f3e6bf', paper: '#f6edd8', edge: '#7a5230', wood: '#5f3f27', plank: '#7e5431', dim: 0 },
    ':root[data-theme="dark"]': { board: '#2a3242', paper: '#1e2531', edge: '#6f5b3a', wood: '#422f24', plank: '#5c412d', dim: 0.38 },
  };

  static brush(width, height) {
    const brush = new Builder();
    brush.canvas = new Canvas(0, 0, width, height);
    return brush;
  }

  /** Six paints close to one another: the grain is seen, and letters over it are still read. */
  static soft(colour, dim = 0) {
    const base = Tint.mix(colour, '#12141f', dim);
    return [Tint.mix(base, '#160d14', 0.72), Tint.mix(base, '#160d14', 0.42), Tint.mix(base, '#160d14', 0.14), base,
            Tint.mix(base, '#fff0b8', 0.09), Tint.mix(base, '#fff0b8', 0.24)];
  }

  static url({ canvas }) {
    return `url(${canvas.enlarged(Material.GRAIN).url})`;
  }

  /** A smooth pattern that meets itself after `wide` pixels: laid side by side, it shows no seam. */
  static wave(x, y, wide, step) {
    const part = x / wide;
    return Chance.smooth(x / step, y) * (1 - part) + Chance.smooth((x - wide) / step, y) * part;
  }

  /** Planks one under another, each as tall as `rows` say. `bare` ones have neither joints nor nails: letters lie there. */
  static planks(ramp, rows, bare = false) {
    const wide = 168;
    const brush = Material.brush(wide, rows.reduce((sum, tall) => sum + tall, 0));
    let top = 0;
    rows.forEach((tall, row) => {
      const joint = (row * 71 + 37) % wide;
      for (let y = 0; y < tall; y += 1) {
        for (let x = 0; x < wide; x += 1) {
          const grain = Material.wave(x, y * 1.7 + row * 31, wide, 13);
          let tone = grain > 0.68 ? 2 : (grain < 0.24 ? 4 : 3);
          if (y === 0) tone = 5;
          if (y === tall - 1 || (x === joint && !bare)) tone = 1;
          brush.put(x, top + y, ramp, tone);
        }
      }
      if (!bare) for (const x of [joint - 4, joint + 4]) brush.nail(x, top + Math.floor(tall / 2) + 1);
      top += tall;
    });
    return Material.url(brush);
  }

  /** Parchment: spots a little darker and a little lighter than the sheet. */
  static sheet(board, edge, light) {
    const wide = 96;
    const brush = Material.brush(wide, wide);
    const [spot, lit] = [Tint.mix(board, edge, 0.05), Tint.mix(board, light, 0.22)];
    for (let y = 0; y < wide; y += 1) {
      for (let x = 0; x < wide; x += 1) {
        const part = y / wide;
        const stain = Material.wave(x, y / 9, wide, 9) * (1 - part) + Material.wave(x, (y - wide) / 9, wide, 9) * part;
        brush.canvas.put(x, y, stain > 0.64 ? spot : (stain < 0.34 ? lit : board));
      }
    }
    return Material.url(brush);
  }

  /** A frame: a beam along each edge, iron on the corners. Its middle is empty: that is where the sheet lies. */
  static frame({ size, thick, corner, wood, iron }) {
    const brush = Material.brush(size, size);
    const last = size - 1;
    for (let y = 0; y < size; y += 1) {
      for (let x = 0; x < size; x += 1) {
        const near = Math.min(x, y, last - x, last - y);
        if (near >= thick) continue;
        const plate = (x < corner || x > last - corner) && (y < corner || y > last - corner);
        const lit = Math.min(x, y) <= Math.min(last - x, last - y);
        const along = Math.min(y, last - y) < Math.min(x, last - x) ? x : y;
        const grain = Material.wave(Builder.mod(along - corner, size - corner * 2), near * 2.3 + (lit ? 0 : 40), size - corner * 2, 7);
        let tone = grain > 0.66 ? 2 : 3;
        if (near === 0 || near === thick - 1) tone = 0;
        else if (near === 1) tone = lit ? 5 : 2;
        else if (near === thick - 2) tone = lit ? 1 : 4;
        // Where the iron ends there is a thin shadow on the wood.
        if (!plate && near > 0 && [corner, last - corner].includes(along)) tone = 1;
        brush.put(x, y, plate ? iron : wood, plate && tone === 2 && near !== 1 ? 3 : tone);
      }
    }
    const at = Math.floor(thick / 2);
    if (corner > thick) for (const x of [at, last - at]) for (const y of [at, last - at]) brush.nail(x, y);
    return Material.url(brush);
  }

  /** The tail of what somebody says, in steps, as everything here is. */
  static tail(paper, edge) {
    const brush = Material.brush(7, 9);
    for (let y = 0; y < 9; y += 1) {
      const from = Math.abs(y - 4) * 1.5;
      for (let x = 0; x < 7; x += 1) {
        if (x >= from) brush.canvas.put(x, y, x < from + 1.5 || y === 0 || y === 8 ? edge : paper);
      }
    }
    return Material.url(brush);
  }

  /** The wall of a container: ribs between two beams. */
  static wall(colour, dim) {
    const ramp = Material.soft(colour, dim);
    const brush = Material.brush(6, 32);
    for (let y = 0; y < 32; y += 1) {
      for (let x = 0; x < 6; x += 1) {
        const beam = y < 3 || y > 28;
        brush.put(x, y, ramp, beam ? [5, 3, 1][y < 3 ? y : y - 29] : [4, 3, 3, 2, 1, 2][x]);
      }
    }
    return Material.url(brush);
  }

  /** Water by the quay: two rows of crests. */
  static waves(dim) {
    const ramp = Material.soft(Material.WATER, dim);
    const brush = Material.brush(16, 8);
    for (let y = 0; y < 8; y += 1) {
      for (let x = 0; x < 16; x += 1) {
        const crest = Math.round(1.5 + Math.sin((x / 16) * Math.PI * 2) * 1.5);
        if (y >= crest) brush.put(x, y, ramp, y === crest ? 5 : (Chance.at(x, y) > 0.86 ? 4 : 3));
      }
    }
    return Material.url(brush);
  }

  /** Everything at one time of day, by the names the style sheet knows it under. */
  static set({ board, paper, edge, wood, plank, dim }) {
    const iron = Builder.ramp(Tint.mix(Material.IRON, '#12141f', dim));
    return {
      wood: Material.planks(Material.soft(wood), [6, 16, 6]),
      boards: Material.planks(Material.soft(plank), [14, 14, 14, 14]),
      plank: Material.planks(Material.soft(plank), [16], true),
      sheet: Material.sheet(board, edge, dim ? '#46506a' : '#fffaf0'),
      frame: Material.frame({ size: 60, thick: 7, corner: 12, wood: Material.soft(Material.BEAM, dim), iron }),
      rim: Material.frame({ size: 24, thick: 3, corner: 3, wood: iron, iron }),
      tail: Material.tail(paper, edge),
      waves: Material.waves(dim),
      'wall-idle': Material.wall(Material.RUST, dim),
      ...Object.fromEntries(Material.PAINTS.map((colour, order) => [`wall-${order}`, Material.wall(colour, dim)])),
    };
  }

  /** Paints it all and hands it to the style sheet. */
  static dress() {
    const style = document.createElement('style');
    style.textContent = Object.entries(Material.TIMES).map(([root, time]) => {
      const named = Object.entries(Material.set(time)).map(([name, url]) => `--art-${name}: ${url};`);
      return `${root} { ${named.join(' ')} }`;
    }).join('\n');
    document.head.append(style);
  }
}
