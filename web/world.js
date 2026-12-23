'use strict';

/*
 * What the map answers, and the questions every page asks of it: whose an address is and which network it stands in.
 *
 * The answer keeps its own fields under their own names: `world.devices`, `world.segments` and the rest are what /api/map sent.
 */

class World {
  /** `past` is the name of the old snapshot this is, as the shelf has it; empty for the present. */
  constructor(answer, past = '') {
    Object.assign(this, answer, { past });
  }

  /** The device with this address, on the network now or by an old lease; undefined when the map knows of none. */
  dweller(ip) {
    return this.devices.find((one) => one.seats.some((seat) => seat.ip === ip));
  }

  /** A device by its key on the map. */
  device(key) {
    return this.devices.find((one) => one.key === key);
  }

  /** A network by its key; undefined for what is none of them: the internet, the router. */
  network(key) {
    return this.segments.find((one) => one.key === key);
  }

  /** The network an address, or another network's address, stands in; undefined when it stands in none. */
  around(address) {
    const spot = Sight.number(String(address).split('/')[0]);
    if (spot === null) return undefined;
    return this.segments.find((one) => {
      const range = Sight.range(one.network);
      return range && range[0] <= spot && spot <= range[1];
    });
  }

  /** The colour of the network an address stands in; stone for one that stands in none. */
  colour(address) {
    return (this.around(address) || { colour: Look.STONE }).colour;
  }
}
