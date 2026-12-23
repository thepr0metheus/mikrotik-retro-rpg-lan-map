'use strict';

/* Grass and flowers: they edge the roads and the square, and moss grows over old stone with the same inks. */

class Grass {
  static INKS = { base: '#5fae45', deep: '#2f7431', dark: '#3f8f38', lit: '#83cc58', tip: '#b4e277' };

  static TUFTS = [
    ['..t...', 't.l.t.', '.lgl.t', '.dgdgl', '..ddd.'],
    ['.t..', '.l.t', 'dglg', '.dd.'],
    ['...t..', '.t.l..', '.lgl.t', 't.dgdl', '.ddgd.', '..dd..'],
  ];

  static FLOWERS = [['.w.', 'wyw', '.w.', '.d.'], ['.p.', 'pyp', '.p.', '.d.'], ['yy', 'yy', '.d']];

  /** A tuft of grass, or once in a while a flower: which one, its number says. */
  static tuft(canvas, x, y, number) {
    const kind = Chance.at(number, 9) > 0.88 ? Grass.FLOWERS : Grass.TUFTS;
    const art = kind[Math.floor(Chance.at(number, 2) * kind.length)];
    canvas.stamp(art, Math.round(x - art[0].length / 2), Math.round(y - art.length + 2), {
      t: Grass.INKS.tip, l: Grass.INKS.lit, g: Grass.INKS.dark, d: Grass.INKS.deep, w: '#ffffff', y: '#ffd84f', p: '#ff9cc2',
    });
  }

  /** Whether there is grass at this pixel of the map: no tuft grows on the sand by the shore. */
  static at(x, y) {
    const [across, down] = [x * Canvas.SIZE, y * Canvas.SIZE];
    const land = Look.land(Look.SHORE + Look.BEACH + 4);
    return across > land.x && across < land.x + land.width && down > land.y && down < land.y + land.height;
  }
}
