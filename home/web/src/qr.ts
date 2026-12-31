// Zero-dependency ISO/IEC 18004 QR Code SVG generator (Byte mode, Versions 1-16, ECC L/M)

export type QrEccLevel = "L" | "M";

export interface QrMatrix {
  version: number;
  size: number;
  modules: Uint8Array;
}

// [ecCodewordsPerBlock, group1Blocks, group1DataCw, group2Blocks, group2DataCw]
type BlockSpec = readonly [number, number, number, number, number];

const RS_BLOCKS_L: readonly BlockSpec[] = [
  [0, 0, 0, 0, 0], // placeholder for index 0
  [7, 1, 19, 0, 0],
  [10, 1, 34, 0, 0],
  [15, 1, 55, 0, 0],
  [20, 1, 80, 0, 0],
  [26, 1, 108, 0, 0],
  [18, 2, 68, 0, 0],
  [20, 2, 78, 0, 0],
  [24, 2, 97, 0, 0],
  [30, 2, 116, 0, 0],
  [18, 2, 68, 2, 69],
  [20, 4, 81, 0, 0],
  [24, 2, 92, 2, 93],
  [26, 4, 107, 0, 0],
  [30, 3, 115, 1, 116],
  [22, 5, 87, 1, 88],
  [24, 5, 98, 1, 99],
];

const RS_BLOCKS_M: readonly BlockSpec[] = [
  [0, 0, 0, 0, 0],
  [10, 1, 16, 0, 0],
  [16, 1, 28, 0, 0],
  [26, 1, 44, 0, 0],
  [18, 2, 32, 0, 0],
  [24, 2, 43, 0, 0],
  [16, 4, 27, 0, 0],
  [18, 4, 31, 0, 0],
  [22, 2, 38, 2, 39],
  [22, 3, 36, 2, 37],
  [26, 4, 43, 1, 44],
  [30, 1, 50, 4, 51],
  [22, 6, 36, 2, 37],
  [22, 8, 37, 1, 38],
  [24, 4, 40, 5, 41],
  [24, 5, 41, 5, 42],
  [28, 7, 45, 3, 46],
];

const ALIGNMENT_COORDS: readonly (readonly number[])[] = [
  [],
  [],
  [6, 18],
  [6, 22],
  [6, 26],
  [6, 30],
  [6, 34],
  [6, 22, 38],
  [6, 24, 42],
  [6, 26, 46],
  [6, 28, 50],
  [6, 30, 54],
  [6, 32, 58],
  [6, 34, 62],
  [6, 26, 46, 66],
  [6, 26, 48, 70],
  [6, 26, 50, 74],
];

const GF_EXP = new Uint8Array(512);
const GF_LOG = new Uint8Array(256);
(() => {
  let x = 1;
  for (let i = 0; i < 255; i++) {
    GF_EXP[i] = x;
    GF_LOG[x] = i;
    x <<= 1;
    if (x & 0x100) x ^= 0x11d;
  }
  for (let i = 255; i < 512; i++) {
    GF_EXP[i] = GF_EXP[i - 255];
  }
})();

function gfMul(a: number, b: number): number {
  if (a === 0 || b === 0) return 0;
  return GF_EXP[GF_LOG[a] + GF_LOG[b]];
}

function rsGeneratorPoly(degree: number): Uint8Array {
  let poly = new Uint8Array([1]);
  for (let i = 0; i < degree; i++) {
    const next = new Uint8Array(poly.length + 1);
    const root = GF_EXP[i];
    for (let j = 0; j < poly.length; j++) {
      next[j] ^= poly[j];
      next[j + 1] ^= gfMul(poly[j], root);
    }
    poly = next;
  }
  return poly;
}

function rsComputeEc(data: Uint8Array, ecLen: number): Uint8Array {
  const gen = rsGeneratorPoly(ecLen);
  const rem = new Uint8Array(ecLen);
  for (let i = 0; i < data.length; i++) {
    const factor = data[i] ^ rem[0];
    rem.copyWithin(0, 1);
    rem[ecLen - 1] = 0;
    if (factor !== 0) {
      for (let j = 0; j < ecLen; j++) {
        rem[j] ^= gfMul(gen[j + 1], factor);
      }
    }
  }
  return rem;
}

function pickVersion(byteLen: number, ecc: QrEccLevel): { version: number; spec: BlockSpec; totalDataCw: number } {
  const table = ecc === "M" ? RS_BLOCKS_M : RS_BLOCKS_L;
  for (let v = 1; v <= 16; v++) {
    const spec = table[v];
    const totalDataCw = spec[1] * spec[2] + spec[3] * spec[4];
    const countBits = v >= 10 ? 16 : 8;
    const neededBits = 4 + countBits + byteLen * 8;
    if (neededBits <= totalDataCw * 8) {
      return { version: v, spec, totalDataCw };
    }
  }
  throw new Error(`QR payload too large (${byteLen} bytes) for ECC-${ecc} V1-16`);
}

function encodeCodewords(payload: Uint8Array, version: number, spec: BlockSpec, totalDataCw: number): Uint8Array {
  const bits: number[] = [];
  const pushBits = (val: number, len: number) => {
    for (let i = len - 1; i >= 0; i--) bits.push((val >>> i) & 1);
  };

  // Byte mode indicator (0100) + character count
  pushBits(0b0100, 4);
  pushBits(payload.length, version >= 10 ? 16 : 8);
  for (let i = 0; i < payload.length; i++) {
    pushBits(payload[i], 8);
  }

  // Terminator (up to 4 zero bits)
  const capBits = totalDataCw * 8;
  const termLen = Math.min(4, capBits - bits.length);
  pushBits(0, termLen);

  // Align to byte boundary
  while (bits.length % 8 !== 0) bits.push(0);

  // Pack data codewords + pad bytes (0xEC, 0x11)
  const dataCw = new Uint8Array(totalDataCw);
  const dataByteCount = bits.length / 8;
  for (let i = 0; i < dataByteCount; i++) {
    let b = 0;
    for (let j = 0; j < 8; j++) b = (b << 1) | bits[i * 8 + j];
    dataCw[i] = b;
  }
  for (let i = dataByteCount; i < totalDataCw; i++) {
    dataCw[i] = (i - dataByteCount) % 2 === 0 ? 0xec : 0x11;
  }

  // Split into RS blocks
  const [ecLen, g1Count, g1Data, g2Count, g2Data] = spec;
  const dataBlocks: Uint8Array[] = [];
  const ecBlocks: Uint8Array[] = [];
  let offset = 0;
  for (let i = 0; i < g1Count; i++) {
    const blk = dataCw.slice(offset, offset + g1Data);
    offset += g1Data;
    dataBlocks.push(blk);
    ecBlocks.push(rsComputeEc(blk, ecLen));
  }
  for (let i = 0; i < g2Count; i++) {
    const blk = dataCw.slice(offset, offset + g2Data);
    offset += g2Data;
    dataBlocks.push(blk);
    ecBlocks.push(rsComputeEc(blk, ecLen));
  }

  // Interleave data codewords, then EC codewords
  const maxDataLen = Math.max(g1Data, g2Data);
  const totalEcCw = (g1Count + g2Count) * ecLen;
  const out = new Uint8Array(totalDataCw + totalEcCw);
  let pos = 0;
  for (let i = 0; i < maxDataLen; i++) {
    for (let b = 0; b < dataBlocks.length; b++) {
      if (i < dataBlocks[b].length) out[pos++] = dataBlocks[b][i];
    }
  }
  for (let i = 0; i < ecLen; i++) {
    for (let b = 0; b < ecBlocks.length; b++) {
      out[pos++] = ecBlocks[b][i];
    }
  }
  return out;
}

function bchFormatBits(ecc: QrEccLevel, mask: number): number {
  const eccBits = ecc === "L" ? 0b01 : 0b00;
  const data = (eccBits << 3) | mask;
  let rem = data << 10;
  for (let i = 4; i >= 0; i--) {
    if (rem & (1 << (i + 10))) rem ^= 0x537 << i;
  }
  return ((data << 10) | rem) ^ 0x5412;
}

function bchVersionBits(version: number): number {
  let rem = version << 12;
  for (let i = 5; i >= 0; i--) {
    if (rem & (1 << (i + 12))) rem ^= 0x1f25 << i;
  }
  return (version << 12) | rem;
}

function placeFunctionPatterns(size: number, version: number): { modules: Uint8Array; reserved: Uint8Array } {
  const modules = new Uint8Array(size * size);
  const reserved = new Uint8Array(size * size);
  const set = (x: number, y: number, dark: boolean) => {
    if (x < 0 || y < 0 || x >= size || y >= size) return;
    modules[y * size + x] = dark ? 1 : 0;
    reserved[y * size + x] = 1;
  };

  // Finder patterns + separators
  const drawFinder = (cx: number, cy: number) => {
    for (let dy = -4; dy <= 4; dy++) {
      for (let dx = -4; dx <= 4; dx++) {
        const x = cx + dx;
        const y = cy + dy;
        const adx = Math.abs(dx);
        const ady = Math.abs(dy);
        const dist = Math.max(adx, ady);
        if (dist === 4) {
          set(x, y, false);
        } else {
          set(x, y, dist !== 2);
        }
      }
    }
  };
  drawFinder(3, 3);
  drawFinder(size - 4, 3);
  drawFinder(3, size - 4);

  // Timing patterns
  for (let i = 8; i < size - 8; i++) {
    const dark = i % 2 === 0;
    set(i, 6, dark);
    set(6, i, dark);
  }

  // Alignment patterns
  const coords = ALIGNMENT_COORDS[version];
  for (let i = 0; i < coords.length; i++) {
    for (let j = 0; j < coords.length; j++) {
      const cx = coords[i];
      const cy = coords[j];
      // Skip corners overlapping finders
      if ((cx === 6 && cy === 6) || (cx === 6 && cy === coords[coords.length - 1]) || (cx === coords[coords.length - 1] && cy === 6)) {
        continue;
      }
      for (let dy = -2; dy <= 2; dy++) {
        for (let dx = -2; dx <= 2; dx++) {
          const dist = Math.max(Math.abs(dx), Math.abs(dy));
          set(cx + dx, cy + dy, dist !== 1);
        }
      }
    }
  }

  // Dark module
  set(8, size - 8, true);

  // Reserve format info cells
  for (let i = 0; i <= 8; i++) {
    if (i !== 6) {
      reserved[8 * size + i] = 1;
      reserved[i * size + 8] = 1;
    }
  }
  for (let i = 0; i < 8; i++) {
    reserved[8 * size + (size - 1 - i)] = 1;
    if (i < 7) reserved[(size - 1 - i) * size + 8] = 1;
  }

  // Version info (v >= 7)
  if (version >= 7) {
    const vbits = bchVersionBits(version);
    for (let i = 0; i < 18; i++) {
      const bit = ((vbits >>> i) & 1) === 1;
      const a = Math.floor(i / 3);
      const b = size - 11 + (i % 3);
      set(a, b, bit);
      set(b, a, bit);
    }
  }

  return { modules, reserved };
}

function drawFormatInfo(modules: Uint8Array, size: number, ecc: QrEccLevel, mask: number): void {
  const fbits = bchFormatBits(ecc, mask);
  const bitAt = (i: number) => ((fbits >>> i) & 1);

  // Top-left copy (LSB at (8, 0) -> MSB at (0, 8))
  for (let i = 0; i <= 5; i++) modules[i * size + 8] = bitAt(i);
  modules[7 * size + 8] = bitAt(6);
  modules[8 * size + 8] = bitAt(7);
  modules[8 * size + 7] = bitAt(8);
  for (let i = 9; i < 15; i++) modules[8 * size + (14 - i)] = bitAt(i);

  // Bottom-left vertical + top-right horizontal copy
  for (let i = 0; i < 8; i++) modules[8 * size + (size - 1 - i)] = bitAt(i);
  for (let i = 8; i < 15; i++) modules[(size - 15 + i) * size + 8] = bitAt(i);
  modules[(size - 8) * size + 8] = 1;
}

function placeDataBits(modules: Uint8Array, reserved: Uint8Array, size: number, codewords: Uint8Array): void {
  const totalBits = codewords.length * 8;
  let bitIdx = 0;
  let upward = true;
  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    for (let step = 0; step < size; step++) {
      const y = upward ? size - 1 - step : step;
      for (let j = 0; j < 2; j++) {
        const x = right - j;
        const idx = y * size + x;
        if (reserved[idx]) continue;
        let bit = 0;
        if (bitIdx < totalBits) {
          bit = (codewords[bitIdx >>> 3] >>> (7 - (bitIdx & 7))) & 1;
          bitIdx++;
        }
        modules[idx] = bit;
      }
    }
    upward = !upward;
  }
}

function maskBit(mask: number, x: number, y: number): boolean {
  switch (mask) {
    case 0: return (x + y) % 2 === 0;
    case 1: return y % 2 === 0;
    case 2: return x % 3 === 0;
    case 3: return (x + y) % 3 === 0;
    case 4: return (Math.floor(y / 2) + Math.floor(x / 3)) % 2 === 0;
    case 5: return ((x * y) % 2) + ((x * y) % 3) === 0;
    case 6: return (((x * y) % 2) + ((x * y) % 3)) % 2 === 0;
    default: return (((x + y) % 2) + ((x * y) % 3)) % 2 === 0;
  }
}

function penaltyScore(modules: Uint8Array, size: number): number {
  let score = 0;
  // Rule 1: runs of 5+ identical modules in rows and cols
  const evalRun = (len: number) => (len >= 5 ? len - 2 : 0);
  for (let y = 0; y < size; y++) {
    let run = 1;
    let prev = modules[y * size];
    for (let x = 1; x < size; x++) {
      const cur = modules[y * size + x];
      if (cur === prev) run++;
      else {
        score += evalRun(run);
        prev = cur;
        run = 1;
      }
    }
    score += evalRun(run);
  }
  for (let x = 0; x < size; x++) {
    let run = 1;
    let prev = modules[x];
    for (let y = 1; y < size; y++) {
      const cur = modules[y * size + x];
      if (cur === prev) run++;
      else {
        score += evalRun(run);
        prev = cur;
        run = 1;
      }
    }
    score += evalRun(run);
  }

  // Rule 2: 2x2 blocks
  for (let y = 0; y < size - 1; y++) {
    for (let x = 0; x < size - 1; x++) {
      const c = modules[y * size + x];
      if (
        c === modules[y * size + x + 1] &&
        c === modules[(y + 1) * size + x] &&
        c === modules[(y + 1) * size + x + 1]
      ) {
        score += 3;
      }
    }
  }

  // Rule 3: finder-like patterns in rows/cols
  const patA = [1, 0, 1, 1, 1, 0, 1, 0, 0, 0, 0];
  const patB = [0, 0, 0, 0, 1, 0, 1, 1, 1, 0, 1];
  for (let y = 0; y < size; y++) {
    for (let x = 0; x <= size - 11; x++) {
      let mA = true;
      let mB = true;
      for (let k = 0; k < 11; k++) {
        const v = modules[y * size + x + k];
        if (v !== patA[k]) mA = false;
        if (v !== patB[k]) mB = false;
        if (!mA && !mB) break;
      }
      if (mA || mB) score += 40;
    }
  }
  for (let x = 0; x < size; x++) {
    for (let y = 0; y <= size - 11; y++) {
      let mA = true;
      let mB = true;
      for (let k = 0; k < 11; k++) {
        const v = modules[(y + k) * size + x];
        if (v !== patA[k]) mA = false;
        if (v !== patB[k]) mB = false;
        if (!mA && !mB) break;
      }
      if (mA || mB) score += 40;
    }
  }

  // Rule 4: dark module balance
  let dark = 0;
  for (let i = 0; i < modules.length; i++) dark += modules[i];
  const pct = (dark * 100) / (size * size);
  score += Math.floor(Math.abs(pct - 50) / 5) * 10;
  return score;
}

export function encodeQrMatrix(text: string, ecc: QrEccLevel = "M"): QrMatrix {
  const bytes = new TextEncoder().encode(text);
  const { version, spec, totalDataCw } = pickVersion(bytes.length, ecc);
  const codewords = encodeCodewords(bytes, version, spec, totalDataCw);
  const size = 17 + version * 4;
  const { modules: base, reserved } = placeFunctionPatterns(size, version);
  placeDataBits(base, reserved, size, codewords);

  let bestMask = 0;
  let bestScore = Infinity;
  let bestModules = base;

  for (let m = 0; m < 8; m++) {
    const candidate = base.slice();
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        const idx = y * size + x;
        if (!reserved[idx] && maskBit(m, x, y)) {
          candidate[idx] ^= 1;
        }
      }
    }
    drawFormatInfo(candidate, size, ecc, m);
    const sc = penaltyScore(candidate, size);
    if (sc < bestScore) {
      bestScore = sc;
      bestMask = m;
      bestModules = candidate;
    }
  }

  void bestMask;
  return { version, size, modules: bestModules };
}

export function renderQrSvg(
  text: string,
  opts?: { ecc?: QrEccLevel; quietZone?: number }
): string {
  const ecc = opts?.ecc ?? "M";
  const q = opts?.quietZone ?? 4;
  const { size, modules } = encodeQrMatrix(text, ecc);
  const total = size + q * 2;
  const parts: string[] = [];

  for (let y = 0; y < size; y++) {
    let x = 0;
    while (x < size) {
      if (modules[y * size + x]) {
        const start = x;
        while (x < size && modules[y * size + x]) x++;
        const run = x - start;
        parts.push(`M${start + q},${y + q}h${run}v1h-${run}z`);
      } else {
        x++;
      }
    }
  }

  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${total} ${total}" shape-rendering="crispEdges" role="img" aria-label="AdGod Home QR Code"><rect width="${total}" height="${total}" fill="#ffffff"/><path d="${parts.join("")}" fill="#0f172a"/></svg>`;
}
