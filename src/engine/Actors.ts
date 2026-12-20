import * as pc from 'playcanvas'
import type { Actor } from '../ipc/bridge'
import { tile } from './AtlasBuilder'
export class Actors {
  private nodes = new Map<number, pc.Entity>()
  private mats = new Map<string, pc.StandardMaterial>()
  constructor(
    private app: pc.Application,
    private atlas: pc.Texture,
  ) {}
  private model(a: Actor) {
    const root = new pc.Entity(a.kind)
    this.app.root.addChild(root)
    const part = (
      col: string,
      x: number,
      y: number,
      z: number,
      w: number,
      h: number,
      d: number,
    ) => {
      let m = this.mats.get(col)
      if (!m) {
        m = new pc.StandardMaterial()
        if (col === 'loot' + a.item.id) {
          const t = tile(a.item.id)
          m.emissiveMap = this.atlas
          m.emissive.set(1, 1, 1)
          m.emissiveMapTiling = new pc.Vec2(1 / 16, 1 / 16)
          m.emissiveMapOffset = new pc.Vec2((t % 16) / 16, (t >> 4) / 16)
        } else m.emissive.fromString('#' + col)
        m.update()
        this.mats.set(col, m)
      }
      const e = new pc.Entity('part')
      root.addChild(e)
      e.addComponent('render', { type: 'box', material: m, castShadows: false })
      e.setLocalPosition(x, y, z)
      e.setLocalScale(w, h, d)
    }
    const k = a.kind
    if (k === 'Loot') part('loot' + a.item.id, 0, 0.16, 0, 0.26, 0.26, 0.26)
    else if (k === 'Arrow') {
      part('a67248', 0, 0, 0, 0.04, 0.04, 0.64)
      part('daded7', 0, 0, -0.31, 0.09, 0.09, 0.13)
    } else if (k === 'Tnt') {
      part('d34732', 0, 0.4, 0, 0.82, 0.82, 0.82)
      part('ffbc55', 0, 0.45, 0, 0.84, 0.16, 0.84)
    } else if (k === 'Ember') {
      part('422e46', 0, 0.41, 0, 1, 0.54, 1.1)
      part('ff742e', 0, 0.57, 0, 0.32, 0.45, 1.12)
      for (const side of [-1, 1]) {
        part('913d35', side * 0.31, 0.69, 0, 0.4, 0.24, 0.96)
        part('ffe45a', side * 0.33, 0.43, -0.56, 0.14, 0.12, 0.08)
        for (let j = -1; j <= 1; j++)
          part('3d2843', side * 0.52, 0.16, j * 0.34, 0.24, 0.29, 0.14)
      }
    } else if (k === 'Cow' || k === 'Sheep') {
      const body = k === 'Cow' ? '824634' : 'e5e1cc'
      part(body, 0, 0.7, 0, 0.85, 0.71, 1.24)
      part('ac8068', 0, 0.87, -0.7, 0.6, 0.59, 0.53)
      part('eab792', 0, 0.76, -0.98, 0.5, 0.21, 0.13)
      for (const side of [-1, 1]) {
        for (const j of [-1, 1])
          part('523537', side * 0.29, 0.24, j * 0.42, 0.21, 0.49, 0.22)
        part('242333', side * 0.19, 0.97, -0.98, 0.09, 0.1, 0.04)
        part('f3d38e', side * 0.29, 1.21, -0.67, 0.13, 0.23, 0.13)
        if (k === 'Cow')
          part('edddbc', side * 0.42, 0.75, -0.12, 0.04, 0.42, 0.45)
      }
    } else {
      const body = k === 'Zombie' ? '537963' : 'c6bd9d'
      part('493d60', 0, 0.95, 0, 0.59, 0.82, 0.4)
      part(body, 0, 1.55, 0, 0.55, 0.53, 0.52)
      part('344053', 0, 1.84, 0, 0.68, 0.15, 0.62)
      for (const side of [-1, 1]) {
        part(body, side * 0.39, 1, -0.19, 0.16, 0.54, 0.25)
        part('392944', side * 0.16, 0.31, 0, 0.22, 0.62, 0.28)
        part('ffb85f', side * 0.14, 1.56, -0.27, 0.12, 0.07, 0.04)
      }
      if (k === 'Archer') part('ae6039', 0.38, 1.05, -0.48, 0.08, 1, 0.09)
    }
    this.nodes.set(a.uid, root)
    return root
  }
  update(actors: Actor[], dt: number, time: number) {
    const visible = new Set<number>()
    for (const a of actors) {
      visible.add(a.uid)
      const p = new pc.Vec3(...a.p)
      let e = this.nodes.get(a.uid)
      if (!e) {
        e = this.model(a)
        e.setPosition(p)
      }
      if (a.kind === 'Loot') {
        p.y += 0.08 * Math.sin(time * 3)
        e.setEulerAngles(0, time * 63, 0)
      } else if (a.kind === 'Arrow') {
        e.lookAt(p.clone().add(new pc.Vec3(...a.v)))
      } else if (Math.abs(a.v[0]) + Math.abs(a.v[2]) > 0.01)
        e.setEulerAngles(0, (Math.atan2(-a.v[0], -a.v[2]) * 180) / Math.PI, 0)
      const s =
        a.swell > 0 ? 1 + a.swell * 0.006 + Math.sin(time * 32) * 0.07 : 1
      e.setLocalScale(s, s, s)
      e.setPosition(
        new pc.Vec3().lerp(e.getPosition(), p, Math.min(1, dt * 18)),
      )
    }
    for (const [id, e] of this.nodes)
      if (!visible.has(id)) {
        e.destroy()
        this.nodes.delete(id)
      }
  }
  destroy() {
    for (const e of this.nodes.values()) e.destroy()
    for (const m of this.mats.values()) m.destroy()
    this.nodes.clear()
    this.mats.clear()
  }
}
