'use strict';

/*
 * The small pictures of the site. A page is known by the picture that hangs on its stand, a device by the one it has on the
 * map, a network by a pennant of its castle's colour. Only the signs of the journal and of the bar are drawn here.
 */

class Icon {
  //: x is the colour of the letters beside the picture: dark on a light button, light on a dark one.
  static INKS = {
    o: '#2d2417', b: '#f3e6bf', d: '#d8c592', l: '#fffaf0', r: '#c8402f', g: '#5fae45', G: '#2f7431', s: '#a19da5', S: '#7c7883',
    t: '#d6d2d2', y: '#ffd34d', Y: '#d99a1e', w: '#ffffff', k: '#1c1209', u: '#4a66a0', n: '#7a5230', N: '#53351d', i: '#6f7788',
    I: '#434a59', e: '#c9d0db', c: '#8d7a5c', x: 'currentColor',
  };

  static GRIDS = {
    // Cobbles moss has grown over: the road is open and nobody walks it.
    moss: ['oooooooooooo', 'ogGggogGgggo', 'oGgsgoGgsGgo', 'ogstsosttssG', 'ossssossssSo', 'oooooooooooo', 'osttsstogGgo', 'osssssSoGggG',
           'oSsssSSoggso', 'GgSSSSSoGsso', 'gGooooooooGo', '.G........g.'],
    // The rule sleeps.
    sleep: ['............', 'uuuuuuu.....', 'uuuuuuu.....', '....uu......', '...uu.......', '..uu...uuuuu', '.uu....uuuuu', 'uuuuuuu..uu.',
            'uuuuuuu.uu..', '.......uuuuu', '.......uuuuu', '............'],
    // A lever turned down.
    lever: ['..oooooo....', '..oeeeIo....', '..oekkIo....', '..oekkIo....', '..oekkIo....', '..oekkIo....', '..oenkIoo...', '..oeknnIoo..',
            '..oeIInnoro.', '..ooooonnrro', '.......oorro', '.........oo.'],
    // A list with nobody in it.
    blank: ['..ooooooo...', '..olllllbo..', '..olbbbbdbo.', '..olbbbbbdo.', '..olbbbbbdo.', '..obrrrrbdo.', '..olbbbbbdo.', '..olbbbbbdo.',
            '..olbbbbbdo.', '..obdddddddo', '..ooooooooo.', '............'],
    // A stone with a sign nobody can read.
    rune: ['..oooooooo..', '.ottsssssSo.', 'otsyyyyyssSo', 'osyyssyyssSo', 'ossssssyysSo', 'osssssyyssSo', 'osssyyyssSSo', 'ossssssssSSo',
           'osssyyssssSo', 'osssyysssSSo', '.oSSSSSSSSo.', '..oooooooo..'],
    // A mask: the name changes on the way.
    mask: ['............', '.ooooo.oooo.', 'olyyyyoyyyyo', 'oyyyyyyyyyyo', 'oykkkyykkkyo', 'oyykkyykkyyo', 'oyyyyyyyyyYo', 'oyyyryyryyYo',
           '.oyyyrryyYo.', '..oYyyyyYo..', '...oYYYYo...', '....oooo....'],
    // Something to look at.
    heed: ['....oooo....', '...oyyyyo...', '...oywyyo...', '...oywyyo...', '...oywyYo...', '....oyyo....', '....oyYo....', '....oooo....',
           '....oyyo....', '...oywyYo...', '....oYYo....', '....oooo....'],
    // The map's own notes.
    notes: ['............', '.oooo..oooo.', 'olllloolllbo', 'olccboobccbo', 'olbbboobbbdo', 'olccboobccdo', 'olbbboobbbdo', 'olccboobccdo',
            'olbbboobbbdo', 'odddooooddo.', '.ooonnnnooo.', '............'],
    // Who sees the map.
    eye: ['............', '............', '...oooooo...', '..owwwwwwo..', '.owwouuowwo.', 'owwouukuowwo', 'owwoukkuowwo', '.owwouuowwo.',
          '..owwwwwwo..', '...oooooo...', '............', '............'],
    door: ['..oooooooo..', '.onnnnnnnno.', '.onNnnnnNno.', '.onNnnnnNno.', '.onNnnnnNno.', '.onNnnnnNno.', '.onNnnnyNno.', '.onNnnnyNno.',
           '.onNnnnnNno.', '.onNnnnnNno.', '.onNnnnnNno.', '.oooooooooo.'],
    // Outside: the arrow of a signpost.
    away: ['............', '............', 'oooooooo....', 'onnnnnnno...', 'onnnnnnnno..', 'onnnnnnnnno.', 'oNnnnnnnnno.', 'oNNNNNNNNo..',
           'oooooooo....', '............', '............', '............'],
    // What a machine is made of: a processor, memory, a disk.
    chip: ['...e.ee.e...', '..oooooooo..', '.oIIIIIIIIo.', 'eoIeeeeeeIoe', '.oIekkkkeIo.', 'eoIekyykeIoe', 'eoIekyykeIoe', '.oIekkkkeIo.',
           'eoIeeeeeeIoe', '.oIIIIIIIIo.', '..oooooooo..', '...e.ee.e...'],
    memory: ['............', 'oooooooooooo', 'oGgggggggggo', 'oGkkgkkgkkgo', 'oGkkgkkgkkgo', 'oGkkgkkgkkgo', 'oGgggggggggo', 'oGGGGGGGGGGo',
             'oyoyoyoyoyyo', 'oyoyoyoyoyyo', 'oooooooooooo', '............'],
    disk: ['...oooooo...', '.ooeeeeeeoo.', 'oeeeeeeeeeio', 'oooeeeeeeooo', 'oiioooooiiIo', 'oiiiiiiiiyIo', 'oooiiiiiiooo', 'oiioooooiiIo',
           'oiiiiiiiiyIo', 'oooiiiiiiooo', '.oooIIIIooo.', '...oooooo...'],
    // The bar: what one looks for things with, the night, and "take it again".
    seek: ['...oooo.....', '..oeeeeo....', '.oewwebbo...', '.oewebbbo...', '.oeebbbbo...', '.oebbbbdo...', '..obbbdo....', '...ooooNo...',
           '......oNno..', '.......oNno.', '........ooo.', '............'],
    moon: ['...ooooo....', '..oyyyyyoo..', '.oyyyoo.....', '.oyyo.......', 'oyyyo.......', 'oyyyo.......', 'oyyyo.....oo', 'oyyyyo...oYo',
           '.oyyyyoooyo.', '.oYyyyyyyYo.', '..ooYYYYoo..', '....oooo....'],
    again: ['............', '...xxxx..xx.', '..xxxxxxxx..', '.xxx...xxxx.', '.xx...xxxxx.', 'xxx.........', 'xxx.......xx', '.xx......xxx',
            '.xxx....xxx.', '..xxxxxxxx..', '....xxxx....', '............'],
  };

  //: A lamp: what is open, what is shut, what is by halves. A word for it always stands beside it, or over the list it is in.
  static LAMP = ['.oooo.', 'oplllo', 'olllbo', 'ollbbo', 'olbbdo', '.oooo.'];
  static TONES = { good: '#4f9d3a', half: '#e0922a', bad: '#c2493a', off: '#8b9099' };

  /** A piece of a drawing — its left upper corner, width and height, in the drawing's own units — `scale` as large. */
  static view(node, [left, top, width, height], scale) {
    return Svg.el('svg', { class: 'icon', viewBox: `${left} ${top} ${width} ${height}`, width: width * scale, height: height * scale,
                           'aria-hidden': 'true' }, node);
  }

  static drawn(rows, inks, scale) {
    const { width, height } = Pixels.size(rows);
    return Icon.view(Sprite.node(Pixels.rects(rows, (mark) => inks[mark])), [0, 0, width, height], scale);
  }

  static of(name, scale = 2) {
    return Icon.drawn(Icon.GRIDS[name], Icon.INKS, scale);
  }

  /** The six paints of one colour by the letters of a picture, and the pole of a flag. */
  static inks(colour) {
    return { ...Builder.inks(Builder.ramp(colour)), s: '#3a2a20' };
  }

  static lamp(tone) {
    const node = Icon.drawn(Icon.LAMP, Icon.inks(Icon.TONES[tone]), 2);
    node.classList.add('lamp');
    return node;
  }

  /** The flag off a castle's tower: a network is known by its colour. */
  static pennant(colour) {
    return Icon.drawn(Builder.FLAG, Icon.inks(colour), 2);
  }

  /** The picture that hangs on a stand, without the stand. */
  static stand(Kind, scale = 1) {
    const { left, top, right, foot } = Stand.PICTURE;
    const stand = new Kind({ x: 0, y: 0 });
    stand.canvas = new Canvas(left, top, right, foot);
    stand.picture(0, 0);
    const size = Canvas.SIZE;
    return Icon.view(stand.canvas.node, [left, top, right - left, foot - top].map((side) => side * size), scale / size);
  }
}

/** The devices' own pictures, the ones they have on the map. */
class Sheet {
  constructor(sprites) {
    this.sprites = sprites;
  }

  static async load() {
    return new Sheet(await Sprites.load('sprites.json'));
  }

  node(kind, x, y, scale) {
    return Sprite.node(this.sprites.icon(kind || ''), { x, y, scale });
  }

  /** A device's picture as its grid and its colours, for whoever paints it on a canvas. */
  grid(kind) {
    return { rows: this.sprites.rows(kind || ''), inks: this.sprites.palette };
  }

  /** The same picture in a line of words. */
  icon(kind, scale = 2) {
    const { width, height } = this.sprites.size(kind || '');
    const node = Icon.view(this.node(kind, 0, 0, 1), [0, 0, width, height], scale);
    node.classList.add('kind');
    return node;
  }
}

// --- pictures of pages whose stand has none that would do, or that have no stand ----------------------------------------

/** The map itself: a sheet on its folds, a dotted way and a cross. It has no stand, for it is where the stands are. */
class MapPicture extends Stand {
  static COLOUR = '#4f8a3f';

  picture(x, foot) {
    const { o, b, d, l } = Stand.PAPER;
    for (let dx = -18; dx <= 18; dx += 1) {
      const fold = Math.floor((dx + 18) / 12.34);
      const inner = (dx + 18) % 12.34;
      const lift = Math.round(fold === 1 ? 2 - inner / 6 : inner / 6);
      for (let y = foot - 20 + lift; y <= foot - 2 + lift; y += 1) {
        const edge = Math.abs(dx) === 18 || y === foot - 20 + lift || y === foot - 2 + lift;
        const green = Chance.smooth(dx / 5 + 9, y / 4) > 0.62;
        this.canvas.put(x + dx, y, edge ? o : (inner < 1 ? d : (green ? '#8fbf6a' : (fold === 1 ? l : b))));
      }
    }
    for (const [dx, dy] of [[-14, -6], [-12, -7], [-9, -8], [-7, -10], [-4, -11], [-1, -11], [2, -10], [5, -9]]) {
      this.canvas.put(x + dx, foot + dy, '#8a3a24');
    }
    for (let step = -2; step <= 2; step += 1) {
      for (const side of [step, -step]) this.canvas.put(x + 10 + step, foot - 9 + side, '#c8402f');
    }
  }
}

/** Hardware: the anvil and the hammer without the glow of the forge, which off its stand would be a mere blot. */
class AnvilPicture extends IronStand {
  static BACK = '#c98a5a';

  glow() {}
}

/** The services: on their stand it is names that hang, so here are the arrows of a signpost alone, larger. */
class ArrowsPicture extends WorldStand {
  static BACK = '#7fb8d8';

  picture(x, foot) {
    this.beam(x - 1, foot - 21, 3, foot);
    this.arrow(x - 14, foot - 19, x + 15, true);
    this.arrow(x - 15, foot - 9, x + 11, false);
  }

  arrow(left, top, right, ahead) {
    const [rim, , dark, base, lit] = Stand.WOOD;
    for (let y = 0; y < 8; y += 1) {
      const cut = Math.abs(y - 3.5) - 0.5;
      const [from, to] = ahead ? [left, Math.round(right - cut)] : [Math.round(left + cut), right];
      for (let x = from; x <= to; x += 1) {
        const edge = y === 0 || y === 7 || x === from || x === to;
        this.canvas.put(x, top + y, edge ? rim : (y === 1 ? lit : (y === 6 ? dark : base)));
      }
    }
  }
}
