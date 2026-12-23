'use strict';

/*
 * The builder: paints, masonry, towers and roofs. The castles, the router's square and the stands are all built of these.
 *
 * Light falls from the upper left on everything there is on the map.
 */

class Builder {
  //: Grey stone, six paints: 0 the outline, 1 deep shadow, 2 shadow, 3 the colour itself, 4 light, 5 glint.
  static STONE = ['#2d2a33', '#56525e', '#7c7883', '#a19da5', '#c2bec2', '#e2dedb'];

  /** Six paints of one colour, from the outline to the glint: shadows go towards blue, light towards warm. */
  static ramp(colour) {
    return [Tint.mix(colour, '#1b1024', 0.78), Tint.mix(colour, '#21153a', 0.5), Tint.mix(colour, '#2a1c44', 0.27),
            colour, Tint.mix(colour, '#fff0b8', 0.34), Tint.mix(colour, '#fffbe6', 0.64)];
  }

  /** The remainder that stays positive to the left of zero too. */
  static mod(value, by) {
    return ((value % by) + by) % by;
  }

  /** Light on a round thing: a glint on the left, shadow on the right. */
  static round(across) {
    if (across < -0.78) return 3;
    if (across < -0.6) return 4;
    if (across < -0.42) return 5;
    if (across < -0.2) return 4;
    if (across < 0.28) return 3;
    return across < 0.7 ? 2 : 1;
  }

  /** The same six paints by the letters of a picture: o the outline, g and d shadows, b the colour, l light, p glint. */
  static inks(ramp) {
    return { o: ramp[0], g: ramp[1], d: ramp[2], b: ramp[3], l: ramp[4], p: ramp[5] };
  }

  /** Masonry: courses of stones, each set half a stone aside, every stone lighter at its top. */
  static masonry(x, up) {
    const course = Math.floor(up / 4);
    const row = up % 4;
    const along = x + (course & 1) * 4;
    if (row === 0 || Builder.mod(along, 8) === 0) return 2;
    const chance = Chance.at(Math.floor(along / 8), course);
    const tone = chance > 0.82 ? 4 : (chance < 0.16 ? 2 : 3);
    return row === 3 ? tone + 1 : tone;
  }

  constructor() {
    this.stone = Builder.STONE;
  }

  put(x, y, ramp, tone) {
    this.canvas.put(x, y, ramp[Math.max(0, Math.min(5, tone))]);
  }

  /** A tower that stands on the ground, with its shadow and an arrow slit. */
  drum(middle, foot, tall, half) {
    this.barrel(middle, foot, tall, half);
    for (let x = middle + half + 1; x < middle + half + 3; x += 1) {
      for (let y = foot - Math.min(tall, 7); y < foot; y += 1) this.canvas.shade(x, y, 0.3);
    }
    if (tall > 12) this.slit(middle, foot - Math.round(tall / 2) - 2);
  }

  /** The round masonry alone. */
  barrel(middle, foot, tall, half) {
    for (let dx = -half; dx <= half; dx += 1) {
      const across = dx / half;
      const base = foot - 2 + Math.round((1 - across * across) * 1.7);
      for (let y = foot - tall; y <= base; y += 1) {
        const up = base - y;
        let tone = Builder.round(across);
        const around = Math.round(Math.asin(across) * half * 1.1) + (Math.floor(up / 4) & 1) * 3;
        if (up % 4 === 0 || Builder.mod(around, 6) === 0) tone -= 1;
        if (y < foot - tall + 2) tone -= 2;
        if (Math.abs(dx) === half || up === 0) tone = 0;
        this.put(middle + dx, y, this.stone, tone);
      }
    }
  }

  nail(x, y) {
    this.canvas.put(x, y, '#3a3f4a');
    this.canvas.put(x, y - 1, '#c9d0db');
  }

  slit(x, y) {
    for (let row = 0; row < 5; row += 1) {
      this.put(x, y + row, this.stone, 0);
      this.put(x + 1, y + row, this.stone, row < 4 ? 1 : 4);
    }
  }

  /** A pointed roof. */
  cone(middle, eaves, tall, half) {
    for (let row = 0; row < tall; row += 1) {
      const whole = Math.round(half * ((row + 1) / tall) ** 0.9);
      for (let dx = -whole; dx <= whole; dx += 1) {
        const edge = Math.abs(dx) === whole;
        let tone = Builder.round(whole ? dx / whole : 0);
        if (row % 3 === 2 && Builder.mod(dx + Math.floor(row / 3) * 2, 4) === 0) tone -= 1;
        this.put(middle + dx, eaves - tall + row, this.colour, edge ? 0 : tone);
      }
    }
    for (let dx = -half; dx <= half; dx += 1) {
      const bow = Math.round((1 - (dx / half) ** 2) * 1.8);
      for (let down = 0; down <= bow; down += 1) {
        this.put(middle + dx, eaves + down, this.colour, down === bow ? 0 : Builder.round(dx / half) - 1);
      }
    }
  }

  static FLAG = ['s......', 'sbll...', 'sbbbll.', 'sbbbbbb', 'sbbdd..', 'sd.....', 's......', 's......'];

  flag(x, y) {
    this.canvas.stamp(Builder.FLAG, x, y, { ...Builder.inks(this.colour), s: '#3a2a20' });
  }

  /** The round shadow under a thing. */
  fall(middle, foot, half) {
    for (let y = -4; y <= 4; y += 1) {
      for (let x = -half; x <= half; x += 1) {
        if ((x / half) ** 2 + (y / 4.5) ** 2 < 1) this.canvas.shade(middle + x + 3, foot - 2 + y, 0.26);
      }
    }
  }

  /**
   * A boulder: its middle, half its width and half its height; `seed` picks which stone it is, `moss` how much of the
   * grass has grown over its top.
   */
  rock(middle, level, wide, tall, seed, moss = 0) {
    const inside = (x, y) => (Math.abs(x - middle) / (wide + 0.3)) ** 3.4 + (Math.abs(y - level) / (tall + 0.3)) ** 3.4 <= 1;
    for (let x = middle - wide; x <= middle + wide; x += 1) {
      let depth = 0;
      const thick = moss && Math.floor(Chance.smooth(x / 2.6 + seed * 5, seed) * 6 * moss) - 1;
      for (let y = level - tall; y <= level + tall; y += 1) {
        if (!inside(x, y)) continue;
        depth += 1;
        const edge = !inside(x - 1, y) || !inside(x + 1, y) || !inside(x, y - 1) || !inside(x, y + 1);
        const light = -((x - middle) / wide) * 0.75 - ((y - level) / tall) * 0.95;
        let tone = light > 0.75 ? 5 : (light > 0.25 ? 4 : (light > -0.45 ? 3 : (light > -1 ? 2 : 1)));
        const pit = Chance.at((x + seed * 7) >> 1, (y + seed * 3) >> 1);
        if (pit < 0.09) tone -= 1;
        else if (pit > 0.94) tone += 1;
        this.put(x, y, this.stone, edge ? 0 : tone);
        if (depth <= thick) {
          const { deep, dark, lit } = Grass.INKS;
          this.canvas.put(x, y, depth === thick ? deep : (depth > 1 ? dark : lit));
        }
      }
    }
  }
}
