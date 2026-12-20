import type { Input } from '../ipc/bridge'
export class InputManager {
  private stop = new AbortController()
  active = true
  private mouse = false
  sensitivity = 0.14
  private pulse = 0
  constructor(
    private canvas: HTMLCanvasElement,
    public state: Input,
  ) {
    const opts = { signal: this.stop.signal }
    const codes: Record<string, number> = {
      KeyW: 1,
      KeyS: 2,
      KeyA: 4,
      KeyD: 8,
      Space: 16,
      ShiftLeft: 32,
      ControlLeft: 64,
      KeyQ: 512,
    }
    const keys = (e: KeyboardEvent) => {
      if (!this.active) return
      const down = e.type === 'keydown'
      if (/^Digit[1-9]$/.test(e.code) && down)
        this.state.slot = Number(e.code.at(-1)) - 1
      const bit = codes[e.code]
      if (bit) {
        e.preventDefault()
        if (down) {
          this.state.keys |= bit
          if (!e.repeat) this.pulse |= bit
        } else this.state.keys &= ~bit
      }
    }
    window.addEventListener('keydown', keys, opts)
    window.addEventListener('keyup', keys, opts)
    window.addEventListener('blur', () => this.clear(), opts)
    canvas.addEventListener('contextmenu', (e) => e.preventDefault(), opts)
    canvas.addEventListener(
      'mousedown',
      (e) => {
        if (!this.active) return
        if (!document.pointerLockElement && !this.mouse) {
          this.capture()
          return
        }
        const bit = e.button === 2 ? 256 : 128
        this.state.keys |= bit
        this.pulse |= bit
      },
      opts,
    )
    window.addEventListener(
      'mouseup',
      (e) => {
        this.state.keys &= ~(e.button === 2 ? 256 : 128)
      },
      opts,
    )
    window.addEventListener(
      'mousemove',
      (e) => {
        if (!this.active || !(this.mouse || document.pointerLockElement)) return
        this.state.yaw -= e.movementX * this.sensitivity
        this.state.pitch = Math.max(
          -89.9,
          Math.min(89.9, this.state.pitch - e.movementY * this.sensitivity),
        )
      },
      opts,
    )
    canvas.addEventListener(
      'wheel',
      (e) => {
        if (this.active)
          this.state.slot = (9 + this.state.slot + Math.sign(e.deltaY)) % 9
      },
      opts,
    )
  }
  take() {
    const v = { ...this.state, keys: this.state.keys | this.pulse }
    this.pulse = 0
    return v
  }
  clear() {
    this.state.keys = this.pulse = 0
  }
  capture() {
    this.active = true
    this.mouse = true
    if (this.canvas.requestPointerLock)
      void Promise.resolve(this.canvas.requestPointerLock()).catch(() => {
        this.mouse = true
      })
  }
  suspend() {
    this.active = false
    this.mouse = false
    this.clear()
    if (document.pointerLockElement) document.exitPointerLock()
  }
  destroy() {
    this.suspend()
    this.stop.abort()
  }
}
