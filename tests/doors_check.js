'use strict';

/* A machine's doors one to a line, and what a note says of a door in a board's room: JSON in, JSON out, no browser. */

const path = require('path');
const { Sight } = require(path.join(__dirname, '..', 'web', 'sight.js'));

const asked = JSON.parse(process.argv[2]);
process.stdout.write(JSON.stringify({
  doors: Sight.doors(asked.labels || []),
  gists: (asked.notes || []).map((note) => Sight.gist(note)),
}));
