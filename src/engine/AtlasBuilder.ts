import { unzipSync } from 'fflate'
import * as pc from 'playcanvas'
import db from '../../registry.json'

export const catalog = [...db.blocks, ...db.items]
export function tile(id: number) {
  const entry = catalog.find((v) => v.id === id)
  if (!entry) return 255
  const xy =
    'icon' in entry
      ? entry.icon
      : (entry.textures.front ??
        entry.textures.side ??
        entry.textures.all ??
        entry.textures.top)
  return (xy?.[0] ?? 15) + 16 * (xy?.[1] ?? 15)
}
const colors =
  '87bd4d 898794 936443 885538 73727a ca9056 3e3943 f5d38a 947f79 c08448 785032 70ac43 c1ecf5 333747 d6835e f9c742 4ae4dd dc3f53 c99055 94542f 756e6c 48424a 73707a d29242 a65e33 914f2b 3487c7 f45124 804833 e9c57e cda45a e6bd74 e0f7ff 93cdf3 8d99b3 bb533e d6723d 9e4933 d34e39 352d4d f8ae48 edd693 e7ddbe e8ba76 9e7246 55392e 875335 68a146 609733 4a903c 72b645 c93030 705e49 5b4046 ffcd59 a6a1a1 908b85 f3bd4b 568450 9b6535 63984a 76523b f0472e'.split(
    ' ',
  )
const accents =
  '985928 39343a e69765 e8edf0 ffbc5a ffd34e 56ebe6 db3442 706783 c7c5da c26444 ffac37 e5faff 535153 78c654 d1b251 ebbe55 df4335 e8a342 ec705c b95536 95b5c8 439edc ff7629'.split(
    ' ',
  )
function paint(ctx: CanvasRenderingContext2D, t: number) {
  let seed = t + 31
  const random = () =>
    (seed = (Math.imul(1664525, seed) + 1013904223) >>> 0) / 4294967296
  const box = (x: number, y: number, w: number, h: number, col: string) => {
    ctx.fillStyle = '#' + col
    ctx.fillRect(x, y, w, h)
  }
  const c = colors[t] ?? 'ffffff'
  if (t >= 128) {
    const i = t - 128,
      s =
        ['cf914d', '97989a', 'dedeea', '51e4d4'][Math.floor((i - 32) / 4)] ??
        (i < 52 ? 'cbd0dd' : '63e1de')
    if ((i >= 32 && i < 48) || i === 0) {
      for (let j = 0; j < 12; j++) box(j + 1, 13 - j, 2, 2, '9d6237')
      if (!i) return
      const k = i % 4
      if (k === 3) {
        for (let j = 0; j < 8; j++) box(6 + j, 8 - j, 2, 2, s)
        for (let j = 0; j < 6; j++) box(3 + j, 6 + j, 1, 2, 'edd48b')
      } else {
        box(k === 0 ? 3 : 8, 2, k === 0 ? 10 : 6, k === 0 ? 3 : 6, s)
        if (k === 0) box(11, 4, 3, 6, s)
        box(9, 2, 4, 1, 'f7f7d2')
      }
    } else if (i >= 48) {
      box(2, 3, 12, 10, s)
      ctx.clearRect(5, i % 4 === 1 ? 2 : 7, 6, i % 4 === 1 ? 4 : 6)
      box(3, 4, 4, 1, 'fff9d5')
    } else if (i >= 21) {
      box(3, 4, 10, 9, 'c8d0d9')
      box(4, 4, 8, 4, accents[i] ?? '888077')
      box(4, 8, 2, 3, 'ffffff')
    } else {
      const a = accents[i] ?? 'dcbd95'
      box(2, 5, 12, 7, a)
      box(4, 3, 8, 11, a)
      box(5, 5, 4, 2, 'ffffff99')
      box(7, 12, 5, 2, '26132955')
      if (i === 17) box(8, 1, 3, 4, '639341')
    }
    return
  }
  if (t === 57 || t === 58 || t === 59 || t === 60) {
    if (t === 57) {
      box(7, 5, 2, 11, '54832a')
      box(4, 9, 4, 2, '86c434')
      box(4, 2, 8, 5, 'ffbc40')
      box(6, 0, 4, 8, 'ffc956')
      box(6, 3, 4, 3, 'b44828')
    }
    if (t === 58 || t === 59) {
      for (let j = 0; j < 6; j++) {
        box(7, 4, 2, 12, c)
        box(5 - (j % 2), 5 + 2 * j, 6 + (j % 3), 1, c)
        box(j, 7 + j, 2, 4, c)
        box(13 - j, 7 + j, 2, 4, c)
      }
    }
    if (t === 60)
      for (let j = 0; j < 4; j++) {
        box(j * 4, 0, 1, 8 + Math.floor(random() * 8), c)
        box(j * 4, 3 + j * 2, 3, 2, c)
      }
    return
  }
  if (t === 28 || t === 50 || t === 51 || t === 52 || t === 62) {
    if (t === 28) {
      box(6, 5, 4, 11, c)
      box(5, 2, 6, 5, 'ff9234')
      box(6, 1, 4, 4, 'fff6a1')
    }
    if (t === 50)
      for (let x = 1; x <= 14; x += 3)
        box(x, Math.floor(random() * 9) + 2, 2, 14, c)
    if (t === 51 || t === 62) {
      box(6, 0, 4, 16, c)
      box(0, 6, 16, 4, c)
    }
    if (t === 52) {
      box(2, 12, 12, 4, '8e8984')
      for (let j = 0; j < 9; j++) box(5 + Math.floor(j / 2), 12 - j, 3, 2, c)
    }
    return
  }
  const ore = t >= 13 && t <= 17
  box(0, 0, 16, 16, ore ? '827e87' : t === 12 ? 'abeaff29' : c)
  for (let j = 0; j < 64; j++) {
    const x = Math.floor(random() * 16),
      y = Math.floor(random() * 16)
    box(
      x,
      y,
      t === 26 || t === 33 ? 5 : 2,
      1 + Math.floor(random() * 2),
      random() < 0.5 ? '180b251d' : 'ffffce1a',
    )
    if (t === 11 && random() < 0.27) ctx.clearRect(x, y, 1, 2)
  }
  if (ore || t === 27 || t === 40)
    for (let i = 0; i < (ore ? 7 : 18); i++) {
      const x = Math.floor(random() * 14),
        y = Math.floor(random() * 14)
      box(x, y, 3, 3, ore ? c : 'ffa728')
      box(x, y, 2, 1, 'ffffff77')
      box(x + 1, y + 3, 2, 1, '36182266')
    }
  if (t === 3)
    for (let x = 0; x < 16; x += 2)
      box(x, 0, 2, 3 + Math.floor(random() * 4), '82b841')
  if ([4, 5, 6, 22, 31, 35, 43, 46].includes(t))
    for (let y = 0; y < 16; y += 4) {
      box(0, y, 16, 1, '25142a66')
      box(0, y + 1, 16, 1, 'ffdd992e')
      for (let x = y % 8; x < 16; x += 8) box(x, y, 1, 4, '25142a66')
    }
  if ([10, 42, 45, 49].includes(t))
    for (let x = 1; x < 16; x += 3) {
      box(x, 0, 1, 16, '32213255')
      box(x - 1, Math.floor(random() * 14), 3, 2, '28181c77')
    }
  if ([9, 41, 44, 12, 18, 19, 20, 21, 23, 24, 25, 53, 54].includes(t)) {
    for (let j = 0; j <= (t === 9 || t === 41 || t === 44 ? 6 : 0); j += 3) {
      ctx.strokeStyle = t === 12 ? '#ddffff' : '#41273499'
      ctx.strokeRect(j + 0.5, j + 0.5, 15 - 2 * j, 15 - 2 * j)
    }
  }
  if (t === 12) {
    ctx.clearRect(2, 2, 12, 12)
    box(3, 5, 3, 1, 'ffffff')
    box(5, 3, 2, 1, 'ffffff')
  }
  if (t === 18 || t === 19)
    for (let j = 0; j < 16; j += 5) {
      box(j, 0, 1, 16, '513237')
      box(0, j, 16, 1, '513237')
    }
  if (t === 21) {
    box(2, 3, 12, 3, '251f2c')
    box(2, 9, 12, 5, '29202a')
    box(4, 12, 8, 2, 'f28a3c')
  }
  if (t === 24 || t === 25 || t === 38) {
    box(0, 5, 16, 2, '36253b')
    if (t === 24) box(6, 4, 4, 5, 'ffce63')
    if (t === 38) box(0, 7, 16, 4, 'fbd68a')
  }
  if (t === 53 || t === 54)
    for (const x of [2, 9])
      for (const y of [2, 9]) box(x, y, 5, 5, t === 54 ? 'fff7ac' : '926543')
}
export class AtlasBuilder {
  canvas = document.createElement('canvas')
  constructor() {
    this.canvas.width = this.canvas.height = 256
    const c = this.canvas.getContext('2d')
    if (!c) throw Error('Canvas 2D')
    for (const i of [...colors.keys(), ...db.items.map((v) => tile(v.id))]) {
      c.save()
      c.translate((i % 16) * 16, (i >> 4) * 16)
      c.beginPath()
      c.rect(0, 0, 16, 16)
      c.clip()
      paint(c, i)
      c.restore()
    }
  }
  async load(file: File) {
    if (file.size > 16000000) throw Error('ZIP > 16 MB')
    let total = 0
    const entries = unzipSync(new Uint8Array(await file.arrayBuffer()), {
      filter: (f) =>
        /\.png$/i.test(f.name) &&
        f.originalSize <= 65536 &&
        (total += f.originalSize) <= 8000000,
    })
    const out = document.createElement('canvas')
    out.width = out.height = 512
    const c = out.getContext('2d')
    if (!c) throw Error('Canvas')
    c.imageSmoothingEnabled = false
    c.drawImage(this.canvas, 0, 0, 512, 512)
    let count = 0
    for (const [path, bytes] of Object.entries(entries)) {
      const name = path
        .split('/')
        .pop()
        ?.replace(/\.png$/i, '')
      for (const b of catalog)
        for (const [face, xy] of Object.entries(
          'icon' in b ? { icon: b.icon } : b.textures,
        )) {
          if (!xy || (name !== b.key && name !== b.key + '_' + face)) continue
          const bitmap = await createImageBitmap(
            new Blob([new Uint8Array(bytes)]),
          )
          if (
            bitmap.width === bitmap.height &&
            [16, 32].includes(bitmap.width)
          ) {
            const x = (xy[0] ?? 0) * 32,
              y = (xy[1] ?? 0) * 32
            c.clearRect(x, y, 32, 32)
            c.drawImage(bitmap, x, y, 32, 32)
            count++
          }
          bitmap.close()
        }
    }
    if (!count) throw Error('Нет подходящих PNG')
    this.canvas = out
  }
  texture(d: pc.GraphicsDevice) {
    const t = new pc.Texture(d, {
      width: this.canvas.width,
      height: this.canvas.height,
      format: pc.PIXELFORMAT_RGBA8,
      mipmaps: false,
      minFilter: pc.FILTER_NEAREST,
      magFilter: pc.FILTER_NEAREST,
      flipY: false,
    })
    t.setSource(this.canvas)
    return t
  }
}
