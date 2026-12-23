import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cachedCrc, convertPico, formatIndex, isPicoRoot, parseIndex, picoHead, PICO_PLATFORMS } from './pico.js';

const FLAG = '-';
const tools = {
  stamp: (size, ms) => `${size}@${ms}`,
  faceMark: (rom, label, shell, tags) => `3|${rom}|${label}|${shell}|${tags.join(',')}`,
  artMark: (boxed, logo) => `1|${boxed}|${logo}`,
  cart: (png, platform, head, shell, stem) => `face ${platform}/${stem} ${png}`,
  art: (boxed, logo) => (boxed || logo ? `art ${boxed} ${logo}` : null),
  fetchArt: async (path) => `<${path}>`,
};

const ART = { 'box-3D': 'NDS/box-3D/K.png', wheel: 'NDS/wheel/K.png' };

const item = (more = {}) => ({
  platform: 'NDS',
  stem: 'Kart',
  rom: async () => new File(['rom'], 'Kart.nds', { lastModified: 5 }),
  label: async () => ({ bytes: 'png', stamp: '3@7' }),
  shell: '',
  tags: [],
  crc: async () => 0xabc,
  entry: () => ART,
  hand: false,
  rejected: false,
  ...more,
});

function card(files = {}, known = new Map()) {
  const log = [];
  const removed = [];
  return {
    files,
    known,
    log,
    removed,
    has: (parts) => parts.join('/') in files,
    put: async (parts, bytes) => {
      log.push(parts.join('/'));
      files[parts.join('/')] = bytes;
    },
    remove: async (parts) => {
      removed.push(parts.join('/'));
      delete files[parts.join('/')];
    },
  };
}

const run = (c, items, more = {}) => convertPico({ ...c, items, tools: { ...tools, ...more } });

test('a card with the _slot folder is a DS Pico card', () => {
  assert.ok(isPicoRoot(['Games', '_slot', '_pico']));
  assert.ok(!isPicoRoot(['Games', '_pico', '_picoboot.nds']));
  assert.deepEqual(PICO_PLATFORMS, ['NDS', 'GBA', 'GBC', 'GB']);
});

test('the index comes back as it was read', () => {
  const text = 'GB/A\t3|1@2|||\nart:GB/A\t1||\n';
  assert.equal(formatIndex(parseIndex(text)), text);
  assert.equal(formatIndex(parseIndex(`junk\n${text}`)), text);
});

test('a checksum is reused only while the rom is the same file', () => {
  const known = parseIndex('crc:NDS/Kart\t00000ABC|3@5\ncrc:NDS/Bad\tzz|3@5\n');
  assert.equal(cachedCrc(known, 'NDS/Kart', '3@5'), 0xabc);
  assert.equal(cachedCrc(known, 'NDS/Kart', '3@6'), null);
  assert.equal(cachedCrc(known, 'NDS/Bad', '3@5'), null);
  assert.equal(cachedCrc(known, 'NDS/Gone', '3@5'), null);
});

test('a DS header carries its banner and the others stop at 0x150', async () => {
  const rom = new Uint8Array(0x2000).map((_, i) => i % 251);
  new DataView(rom.buffer).setUint32(0x68, 0x1000, true);
  const ds = await picoHead('NDS', new File([rom], 'a.nds'));
  assert.deepEqual([...ds], [...rom.slice(0, 0x200), ...rom.slice(0x1000, 0x1840)]);
  assert.equal((await picoHead('GB', new File([rom], 'a.gb'))).length, 0x150);
  new DataView(rom.buffer).setUint32(0x68, 0, true);
  assert.equal((await picoHead('NDS', new File([rom], 'a.nds'))).length, 0x200);
  assert.equal((await picoHead('NDS', new File(['tiny'], 'a.nds'))).length, 4);
});

test('a new cart gets its face, its box art and its marks', async () => {
  const c = card();
  const out = await run(c, [item()]);
  assert.deepEqual(out, { count: 1, left: [], offline: 0 });
  assert.equal(c.files['labels/NDS/Kart.slf'], 'face NDS/Kart png');
  assert.equal(c.files['art/NDS/Kart.sla'], 'art <NDS/box-3D/K.png> <NDS/wheel/K.png>');
  assert.equal(
    c.files['labels/index.txt'] && new TextDecoder().decode(c.files['labels/index.txt']),
    'NDS/Kart\t3|3@5|3@7||\nart:NDS/Kart\t1|NDS/box-3D/K.png|NDS/wheel/K.png\ncrc:NDS/Kart\t00000ABC|3@5\n',
  );
});

test('a second save writes nothing and reads no checksum', async () => {
  const c = card();
  await run(c, [item()]);
  c.log.length = 0;
  const crc = async () => assert.fail('hashed again');
  const out = await run(c, [item({ crc })]);
  assert.equal(out.count, 0);
  assert.deepEqual(c.log, []);
});

test('a changed label or shell redraws the face alone', async () => {
  for (const change of [{ label: async () => ({ bytes: 'new', stamp: '3@8' }) }, { shell: 'auto 112233 clear' }]) {
    const c = card();
    await run(c, [item()]);
    c.log.length = 0;
    await run(c, [item(change)]);
    assert.deepEqual(c.log, ['labels/NDS/Kart.slf', 'labels/index.txt']);
  }
});

test('a face that went missing is drawn again', async () => {
  const c = card();
  await run(c, [item()]);
  delete c.files['labels/NDS/Kart.slf'];
  assert.equal((await run(c, [item()])).count, 1);
});

test('a label with no date yet leaves no mark behind', async () => {
  const c = card();
  await run(c, [item()]);
  await run(c, [item({ label: async () => ({ bytes: 'zip', stamp: null }) })]);
  assert.equal(c.files['labels/NDS/Kart.slf'], 'face NDS/Kart zip');
  assert.ok(!c.known.has('NDS/Kart'));
});

test('box art follows a game chosen by hand and stays afterwards', async () => {
  const c = card();
  await run(c, [item()]);
  const other = { 'box-3D': 'NDS/box-3D/Z.png' };
  await run(c, [item({ hand: true, entry: () => other })]);
  assert.equal(c.files['art/NDS/Kart.sla'], 'art <NDS/box-3D/Z.png> null');
  await run(c, [item()]);
  assert.equal(c.files['art/NDS/Kart.sla'], 'art <NDS/box-3D/Z.png> null');
});

test('No match takes the box art away for good', async () => {
  const c = card();
  await run(c, [item()]);
  await run(c, [item({ rejected: true })]);
  assert.deepEqual(c.removed, ['art/NDS/Kart.sla']);
  assert.equal(c.known.get('art:NDS/Kart'), `1|${FLAG}|${FLAG}`);
  await run(c, [item()]);
  assert.ok(!('art/NDS/Kart.sla' in c.files));
});

test('a game the art set lacks keeps whatever box art is there', async () => {
  const c = card({ 'art/NDS/Kart.sla': 'mine' });
  const out = await run(c, [item({ entry: () => null })]);
  assert.equal(c.files['art/NDS/Kart.sla'], 'mine');
  assert.equal(out.offline, 0);
});

test('art that will not download is counted and tried again', async () => {
  const c = card();
  const fetchArt = async () => {
    throw new Error('offline');
  };
  const out = await run(c, [item()], { fetchArt });
  assert.deepEqual([out.count, out.offline], [1, 1]);
  assert.ok(!c.known.has('art:NDS/Kart'));
  await run(c, [item()]);
  assert.ok('art/NDS/Kart.sla' in c.files);
});

test('one cart that fails does not stop the rest', async () => {
  const bad = item({
    stem: 'Bad',
    rom: async () => {
      throw new Error('gone');
    },
  });
  const c = card();
  const out = await run(c, [bad, item()]);
  assert.deepEqual([out.count, out.left], [1, ['Bad (gone)']]);
});

test('a card replaced midway stops the work', async () => {
  const c = card();
  assert.equal(await convertPico({ ...c, items: [item()], tools, alive: () => false }), null);
  assert.deepEqual(c.log, []);
});
