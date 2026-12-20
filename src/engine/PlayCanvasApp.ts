import { skyMaterial } from './Shaders'
import { Actors } from './Actors'
import { AudioEngine } from './AudioEngine'
import * as pc from 'playcanvas'
import { ChunkRenderer } from './ChunkRenderer'
import { AtlasBuilder } from './AtlasBuilder'
import { frame, type Frame, type Input } from '../ipc/bridge'
export interface Stats {
  f: Frame
  fps: number
  calls: number
  count: number
}
import { InputManager } from './InputManager'
import { PhysicsClient } from './PhysicsClient'
export class View {
  private sky = skyMaterial()
  private dome: pc.Entity
  actors: Actors
  audio = new AudioEngine()
  controls: InputManager
  physics = new PhysicsClient()
  private particles: { node: pc.Entity; v: pc.Vec3; life: number }[] = []
  private chip = new pc.StandardMaterial()
  private sun = new pc.Color()
  app: pc.Application
  cam: pc.Entity
  terrain: ChunkRenderer
  tex: pc.Texture
  f?: Frame
  input = { yaw: 0, pitch: -18, keys: 0, slot: 0 }
  mode = 0
  elapsed = 0
  dead = false
  private resize = () =>
    this.app.resizeCanvas(window.innerWidth, window.innerHeight)
  constructor(
    readonly canvas: HTMLCanvasElement,
    atlas: AtlasBuilder,
    readonly show: (s: Stats) => void,
    readonly fail: (s: string) => void,
    initial: Input,
  ) {
    const app = (this.app = new pc.Application(canvas, {
      graphicsDeviceOptions: {
        antialias: false,
        alpha: false,
        powerPreference: 'high-performance',
      },
    }))
    this.dome = new pc.Entity('Sky', app)
    this.dome.addComponent('render', {
      type: 'box',
      material: this.sky,
      castShadows: false,
    })
    this.dome.setLocalScale(100, 100, 100)
    app.root.addChild(this.dome)
    this.cam = new pc.Entity('Eyes', app)
    this.input = initial
    this.controls = new InputManager(canvas, this.input)
    this.chip.emissive.set(0.63, 0.48, 0.29)
    this.chip.update()
    app.setCanvasFillMode(pc.FILLMODE_FILL_WINDOW)
    app.setCanvasResolution(pc.RESOLUTION_AUTO)
    this.resize()
    window.addEventListener('resize', this.resize)
    this.cam.addComponent('camera', {
      fov: 73,
      nearClip: 0.035,
      farClip: 540,
      clearColor: new pc.Color(0.46, 0.68, 0.94),
    })
    app.root.addChild(this.cam)
    this.terrain = new ChunkRenderer(app)
    this.tex = atlas.texture(app.graphicsDevice)
    this.actors = new Actors(this.app, this.tex)
    app.on('update', (dt: number) => this.draw(dt))
    app.start()
    void this.poll()
  }
  reload(atlas: AtlasBuilder) {
    const old = this.tex
    this.tex = atlas.texture(this.app.graphicsDevice)
    this.actors.destroy()
    this.actors = new Actors(this.app, this.tex)
    old.destroy()
  }
  async poll() {
    try {
      const f = await frame(this.controls.take())
      if (this.dead) return
      this.f = f
      for (const e of f.events.slice(0, 12)) this.audio.play(e, f.pos)
      this.physics.reconcile(f)
      for (const e of f.events)
        if (e.sound === 'break' || e.sound === 'boom')
          for (let i = 0; i < 12 && this.particles.length < 120; i++) {
            const node = new pc.Entity('chip')
            node.addComponent('render', { type: 'box', material: this.chip })
            node.setLocalScale(0.09, 0.08, 0.08)
            node.setPosition(...e.p)
            this.app.root.addChild(node)
            this.particles.push({
              node,
              v: new pc.Vec3(
                Math.random() * 5 - 2.5,
                Math.random() * 5,
                Math.random() * 5 - 2.5,
              ),
              life: 0.48,
            })
          }
      this.terrain.update(f, this.fail)
      this.show({
        f,
        fps: this.app.stats.frame.fps,
        calls: this.app.stats.drawCalls.total,
        count: this.terrain.chunks.size,
      })
    } catch (e) {
      this.fail(String(e))
    }
    if (!this.dead) setTimeout(() => void this.poll(), 40)
  }
  draw(dt: number) {
    const f = this.f
    if (!f) return
    this.elapsed += dt
    this.actors.update(f.entities, dt, this.elapsed)
    this.cam.setPosition(this.physics.eye(f, dt))
    for (let i = this.particles.length - 1; i >= 0; i--) {
      const p = this.particles[i]
      if (!p) continue
      p.life -= dt
      p.v.y -= 16 * dt
      p.node.translate(p.v.x * dt, p.v.y * dt, p.v.z * dt)
      if (p.life <= 0) {
        p.node.destroy()
        this.particles.splice(i, 1)
      }
    }
    if (f.replay) {
      this.input.pitch = f.pitch
      this.input.yaw = f.yaw
    }
    this.cam.setEulerAngles(this.input.pitch, this.input.yaw, 0)
    const [a, b] = f.corners
    if (a) {
      const v = new pc.Vec3(...a),
        w = new pc.Vec3(...(b ?? f.player.target ?? a))
      const lo = new pc.Vec3(
        Math.min(v.x, w.x),
        Math.min(v.y, w.y),
        Math.min(v.z, w.z),
      )
      const hi = new pc.Vec3(
        Math.max(v.x, w.x) + 1,
        Math.max(v.y, w.y) + 1,
        Math.max(v.z, w.z) + 1,
      )
      this.app.drawWireAlignedBox(
        lo,
        hi,
        new pc.Color(0.1, 1, 0.93, 0.78),
        false,
      )
    }
    const arc = Math.sin((f.ticks * Math.PI) / 12000)
    const day = Math.max(0, Math.min(1, arc * 3 + 0.45))
    const twilight = Math.max(0, 1 - Math.abs(arc) * 5)
    this.sun.lerp(
      new pc.Color(0.043, 0.063, 0.13),
      new pc.Color(0.47, 0.655, 1),
      day,
    )
    this.sun.lerp(this.sun, new pc.Color(1, 0.494, 0.278), twilight)
    if (this.cam.camera) this.cam.camera.clearColor = this.sun
    const sky = new Float32Array([
      this.sun.r + 0.25 * day,
      this.sun.g + 0.18 * day,
      this.sun.b,
    ])
    this.dome.setPosition(this.cam.getPosition())
    this.sky.setParameter(
      'zenith',
      new Float32Array([this.sun.r, this.sun.g, this.sun.b]),
    )
    this.sky.setParameter('horizon', sky)
    this.sky.setParameter('daylight', day)
    this.sky.setParameter('seconds', this.elapsed)
    const east = Math.cos((f.ticks * Math.PI) / 12000)
    this.sky.setParameter(
      'sunDir',
      new Float32Array([east * 0.6, arc, -east * 0.8]),
    )
    for (const m of this.terrain.materials) {
      m.setParameter('clock', this.elapsed)
      m.setParameter('atlas', this.tex)
      m.setParameter('sky', sky)
      m.setParameter('sun', 0.18 + 0.82 * day)
      m.setParameter(
        'target',
        new Float32Array([
          ...(f.player.target ?? [0, -3, 0]),
          f.player.progress,
        ]),
      )
      m.setParameter('hand', f.held === 22 ? 1.6 : 0)
      m.setParameter('rangeFog', 16 * f.radius)
      m.setParameter('mode', this.mode)
    }
  }
  destroy() {
    this.dead = true
    window.removeEventListener('resize', this.resize)
    this.actors.destroy()
    this.audio.destroy()
    this.dome.destroy()
    this.sky.destroy()
    this.terrain.destroy()
    this.tex.destroy()
    this.controls.destroy()
    this.chip.destroy()
    this.app.destroy()
  }
}
