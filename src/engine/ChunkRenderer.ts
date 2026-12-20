import * as pc from 'playcanvas'
import { terrain } from './Shaders'
import { mesh, type Frame } from '../ipc/bridge'
// The WebGL backend passes views directly to bufferData. The upstream declarations only list ArrayBuffer.
declare module 'playcanvas' {
  interface VertexBuffer {
    setData(data: Float32Array<ArrayBuffer>): boolean
  }
  interface IndexBuffer {
    setData(data: Uint32Array<ArrayBuffer>): boolean
  }
}
// Tall chunk columns overlap the default enclosing sphere even behind the camera.
// For each plane, test the corner farthest along the inward normal.
export function columnVisible(frustum: pc.Frustum, x: number, z: number) {
  for (const { normal, distance } of frustum.planes) {
    const px = x * 16 + (normal.x > 0 ? 16 : 0)
    const pz = z * 16 + (normal.z > 0 ? 16 : 0)
    const py = normal.y > 0 ? 257 : -1
    if (normal.x * px + normal.y * py + normal.z * pz + distance < 0)
      return false
  }
  return true
}
const id = (x: number, z: number) => x + ',' + z
export class ChunkRenderer {
  readonly materials = [0, 1, 2].map(terrain)
  readonly chunks = new Map<string, pc.Entity>()
  private waiting = new Map<string, [number, number]>()
  private flight = new Set<string>()
  private visible = new Set<string>()
  private format: pc.VertexFormat
  private dead = false
  constructor(private app: pc.Application) {
    this.format = new pc.VertexFormat(app.graphicsDevice, [
      { semantic: pc.SEMANTIC_POSITION, components: 3, type: pc.TYPE_FLOAT32 },
      { semantic: pc.SEMANTIC_TEXCOORD0, components: 2, type: pc.TYPE_FLOAT32 },
      {
        semantic: pc.SEMANTIC_COLOR,
        components: 4,
        type: pc.TYPE_UINT8,
        normalize: false,
      },
    ])
  }
  private add(buffer: ArrayBuffer, key: string) {
    if (!buffer.byteLength) return
    const h = new DataView(buffer)
    if (h.getUint32(0, true) !== 0x42534d48) throw Error('BSMH')
    const x = h.getInt32(4, true),
      z = h.getInt32(8, true)
    if (id(x, z) !== key) throw Error('BSMH coordinates')
    let cursor = 32
    const node = new pc.Entity(key)
    const instances: pc.MeshInstance[] = []
    this.materials.forEach((mat, i) => {
      const count = h.getUint32(12 + i * 8, true)
      const vertices = new Float32Array(buffer, cursor, count * 6)
      cursor += vertices.byteLength
      const num =
        i === 2
          ? (buffer.byteLength - cursor) / 4
          : h.getUint32(16 + i * 8, true)
      const indices = new Uint32Array(buffer, cursor, num)
      cursor += indices.byteLength
      if (!count) return
      const d = this.app.graphicsDevice
      const vb = new pc.VertexBuffer(d, this.format, count)
      const ib = new pc.IndexBuffer(d, pc.INDEXFORMAT_UINT32, num)
      vb.setData(vertices)
      ib.setData(indices)
      const geometry = new pc.Mesh(d)
      geometry.vertexBuffer = vb
      geometry.indexBuffer[0] = ib
      geometry.primitive[0] = {
        type: pc.PRIMITIVE_TRIANGLES,
        base: 0,
        baseVertex: 0,
        count: num,
        indexed: true,
      }
      geometry.aabb = new pc.BoundingBox(
        new pc.Vec3(8, 128, 8),
        new pc.Vec3(8, 129, 8),
      )
      const instance = new pc.MeshInstance(geometry, mat, node)
      instance.isVisibleFunc = (camera: { frustum: pc.Frustum }) =>
        columnVisible(camera.frustum, x, z)
      instances.push(instance)
    })
    node.addComponent('render', {
      meshInstances: instances,
      castShadows: false,
      receiveShadows: false,
    })
    node.setPosition(x * 16, 0, z * 16)
    this.chunks.get(key)?.destroy()
    this.chunks.set(key, node)
    this.app.root.addChild(node)
  }
  update(f: Frame, fail: (s: string) => void) {
    const a = Math.floor(f.pos[0] / 16),
      b = Math.floor(f.pos[2] / 16),
      r = f.radius
    const visible = new Set<string>()
    for (let x = a - r; x <= a + r; x++)
      for (let z = b - r; z <= b + r; z++) visible.add(id(x, z))
    this.visible = visible
    for (const [k, n] of this.chunks)
      if (!visible.has(k)) {
        // RenderComponent owns the instances. Last reference destroys mesh and both GPU buffers.
        n.destroy()
        this.chunks.delete(k)
      }
    for (const [x, z] of f.updated)
      if (visible.has(id(x, z))) this.waiting.set(id(x, z), [x, z])
    for (const k of this.waiting.keys())
      if (!visible.has(k)) this.waiting.delete(k)
    const distance = ([x, z]: [number, number]) => (x - a) ** 2 + (z - b) ** 2
    for (const [k, p] of [...this.waiting].sort(
      (l, r) => distance(l[1]) - distance(r[1]),
    )) {
      if (this.flight.size >= 5) break
      if (this.flight.has(k)) continue
      this.waiting.delete(k)
      this.flight.add(k)
      mesh(...p)
        .then((data) => {
          if (!this.dead && this.visible.has(k)) this.add(data, k)
        })
        .catch((e) => fail(String(e)))
        .finally(() => this.flight.delete(k))
    }
  }
  destroy() {
    this.dead = true
    for (const n of this.chunks.values()) n.destroy()
    this.chunks.clear()
    this.waiting.clear()
    this.materials.forEach((m) => m.destroy())
  }
}
