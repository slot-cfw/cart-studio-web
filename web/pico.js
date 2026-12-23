export const PICO_PLATFORMS = ['NDS', 'GBA', 'GBC', 'GB'];

export const isPicoRoot = (names) => names.some((name) => name.toLowerCase() === '_slot');

const AT_ONCE = 4;
const DS_HEADER = 0x200;
const DS_BANNER = 0x840;
const GB_HEADER = 0x150;

export function parseIndex(text) {
  const known = new Map();
  for (const line of text.split('\n')) {
    const at = line.indexOf('\t');
    if (at >= 0) known.set(line.slice(0, at), line.slice(at + 1));
  }
  return known;
}

export const formatIndex = (known) =>
  [...known]
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([name, mark]) => `${name}\t${mark}\n`)
    .join('');

export function cachedCrc(known, name, stamp) {
  const [, crc, at] = /^([0-9A-F]{8})\|(.*)$/i.exec(known.get(`crc:${name}`) ?? '') ?? [];
  return crc && at === stamp ? parseInt(crc, 16) : null;
}

export async function picoHead(platform, file) {
  const read = async (from, size) => new Uint8Array(await file.slice(from, from + size).arrayBuffer());
  if (platform !== 'NDS') return read(0, GB_HEADER);
  const header = await read(0, DS_HEADER);
  const at = header.length < 0x6c ? 0 : new DataView(header.buffer).getUint32(0x68, true);
  if (at === 0) return header;
  const banner = await read(at, DS_BANNER);
  const out = new Uint8Array(header.length + banner.length);
  out.set(header);
  out.set(banner, header.length);
  return out;
}

export const picoCode = (head) => {
  const code = String.fromCharCode(...head.slice(0x0c, 0x10));
  return /^[A-Z0-9]{4}$/.test(code) ? code : '';
};

export async function convertPico({ items, known, has, put, remove, tools, progress = () => {}, alive = () => true }) {
  const before = formatIndex(known);
  const none = tools.artMark('-', '-');
  const version = none.slice(0, none.indexOf('|') + 1);
  const left = [];
  let count = 0;
  let offline = 0;
  let done = 0;

  const face = async (item, name, rom) => {
    const path = ['labels', item.platform, `${item.stem}.slf`];
    const { bytes, stamp } = await item.label();
    const mark = stamp === null ? null : tools.faceMark(rom, stamp, item.shell, item.tags);
    if (mark !== null && known.get(name) === mark && has(path)) return;
    const head = await picoHead(item.platform, await item.rom());
    if (!alive()) return;
    await put(path, tools.cart(bytes, item.platform, head, item.shell, item.stem, item.tags));
    if (mark === null) known.delete(name);
    else known.set(name, mark);
    count++;
  };

  const art = async (item, name, rom) => {
    const path = ['art', item.platform, `${item.stem}.sla`];
    const key = `art:${name}`;
    const now = known.get(key);
    if (item.rejected) {
      if (has(path)) await remove(path);
      known.set(key, none);
      return;
    }
    if (!item.hand && (now === none || (has(path) && now?.startsWith(version)))) return;
    let crc = cachedCrc(known, name, rom);
    if (crc === null) {
      crc = await item.crc();
      known.set(`crc:${name}`, `${crc.toString(16).toUpperCase().padStart(8, '0')}|${rom}`);
    }
    const entry = item.entry(crc);
    const [boxed, logo] = [entry?.['box-3D'] ?? '', entry?.wheel ?? ''];
    const mark = tools.artMark(boxed, logo);
    if (!boxed && !logo) {
      if (!has(path)) known.set(key, mark);
      return;
    }
    if (now === mark && has(path)) return;
    let got;
    try {
      got = await Promise.all([boxed, logo].map((p) => (p ? tools.fetchArt(p) : null)));
    } catch {
      offline++;
      return;
    }
    if (!alive()) return;
    const made = tools.art(...got);
    if (!made) return;
    await put(path, made);
    known.set(key, mark);
  };

  const queue = [...items];
  const work = async () => {
    while (queue.length && alive()) {
      const item = queue.shift();
      const name = `${item.platform}/${item.stem}`;
      try {
        const file = await item.rom();
        const rom = tools.stamp(file.size, file.lastModified);
        await face(item, name, rom);
        if (alive()) await art(item, name, rom);
      } catch (e) {
        if (e instanceof WebAssembly.RuntimeError) throw e;
        left.push(`${item.stem} (${e.message})`);
      }
      progress(++done, items.length);
      await new Promise((r) => setTimeout(r, 0));
    }
  };
  await Promise.all(Array.from({ length: AT_ONCE }, work));
  if (!alive()) return null;
  const after = formatIndex(known);
  if (after !== before || !has(['labels', 'index.txt'])) {
    await put(['labels', 'index.txt'], new TextEncoder().encode(after));
  }
  return { count, left, offline };
}
