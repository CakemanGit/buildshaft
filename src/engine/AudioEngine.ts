import type { Effect, Point } from '../ipc/bridge'
export class AudioEngine {
  private context?: AudioContext
  volume = 0.42
  private unlock = () => {
    this.context ??= new AudioContext()
    void this.context.resume()
  }
  constructor() {
    window.addEventListener('mousedown', this.unlock)
  }
  play(e: Effect, ear: Point) {
    const c = this.context
    if (!c || !this.volume) return
    const dist = Math.hypot(...e.p.map((n, i) => n - (ear[i] ?? 0)))
    if (dist > 50) return
    const boom = e.sound === 'boom',
      hiss = e.sound === 'hiss'
    const duration = boom
      ? 0.88
      : hiss
        ? 0.53
        : e.sound === 'step'
          ? 0.105
          : 0.18
    const buf = c.createBuffer(
        1,
        Math.ceil(duration * c.sampleRate),
        c.sampleRate,
      ),
      wave = buf.getChannelData(0)
    const freq = boom
      ? 65
      : e.sound === 'pickup'
        ? 950
        : [5, 9, 17, 19, 31, 33].includes(e.id)
          ? 180
          : [2, 3, 7, 8].includes(e.id)
            ? 110
            : 310
    for (let i = 0; i < wave.length; i++) {
      const t = i / c.sampleRate
      const tone = Math.sin(t * Math.PI * 2 * freq * (1 - t * 0.55))
      wave[i] =
        (hiss
          ? Math.random() * 2 - 1
          : tone * 0.5 + (Math.random() - 0.5) * (boom ? 1.6 : 0.7)) *
        Math.exp((-t * 5) / duration)
    }
    const src = c.createBufferSource(),
      low = c.createBiquadFilter(),
      gain = c.createGain(),
      pan = c.createStereoPanner()
    src.buffer = buf
    low.type = 'lowpass'
    low.frequency.value = Math.max(320, 16000 / (1 + 3 * e.walls))
    pan.pan.value = Math.tanh((e.p[0] - ear[0]) * 0.16)
    gain.gain.value = (this.volume * (boom ? 1 : 0.55)) / (1 + dist * 0.22)
    src.connect(low).connect(gain).connect(pan).connect(c.destination)
    src.onended = () => {
      src.disconnect()
      low.disconnect()
      gain.disconnect()
      pan.disconnect()
    }
    src.start()
  }
  destroy() {
    window.removeEventListener('mousedown', this.unlock)
    void this.context?.close()
  }
}
