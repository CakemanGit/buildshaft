import * as pc from 'playcanvas'
import type { Frame } from '../ipc/bridge'
export class PhysicsClient {
  private base = new pc.Vec3()
  private aim = new pc.Vec3()
  private age = 0
  private tick = -1
  private fraction = 0
  reconcile(f: Frame) {
    if (f.ticks === this.tick) return
    this.age = 0
    this.tick = f.ticks
    this.aim.set(...f.pos)
    if (this.base.distance(this.aim) > 2) this.base.copy(this.aim)
  }
  eye(f: Frame, dt: number) {
    this.fraction = Math.min(0.1, this.fraction + dt)
    const m = f.player.movement
    while (this.fraction >= 1 / 165) {
      this.fraction -= 1 / 165
      if (this.age < 0.05) {
        this.aim.addScaled(new pc.Vec3(...m.vel), 1 / 165)
        this.age += 1 / 165
      }
      this.base.lerp(this.base, this.aim, 0.28)
    }
    const bob = m.grounded ? 0.035 * Math.sin((m.stride * Math.PI) / 1.2) : 0
    return this.base
      .clone()
      .add(new pc.Vec3(0, (m.crouch ? 1.27 : 1.62) + bob, 0))
  }
}
