import { useState } from 'react'
import { command } from '../ipc/bridge'
import type { Stats } from '../engine/PlayCanvasApp'
const suggestions = [
  '/save',
  '/blueprint',
  '/give ',
  '/gamemode creative',
  '/gamemode survival',
  '/gamemode spectator',
  '/fly',
  '/seed',
  '/time set day',
  '/time set night',
  '/tp ',
  '/profiler',
  '/radius ',
]
const history: string[] = []
export function Console({
  profile,
  close,
}: {
  profile: () => void
  close: () => void
}) {
  const [value, set] = useState(''),
    [log, reply] = useState<string[]>([]),
    [index, seek] = useState(history.length)
  return (
    <section className="terminal">
      <pre>{log.slice(-8).join('\n')}</pre>
      <input
        autoFocus
        placeholder="Команда · Tab для подсказки"
        value={value}
        onChange={(e) => set(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') close()
          if (e.key === 'Tab') {
            e.preventDefault()
            set(suggestions.find((s) => s.startsWith(value)) ?? value)
          }
          if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
            const next = Math.max(
              0,
              Math.min(history.length, index + (e.key === 'ArrowUp' ? -1 : 1)),
            )
            seek(next)
            set(history[next] ?? '')
          }
          if (e.key === 'Enter' && value.trim()) {
            history.push(value)
            seek(history.length)
            set('')
            if (value === '/profiler') {
              profile()
              close()
            } else
              void command(value)
                .then((msg) => reply((l) => [...l, msg]))
                .catch((e) => reply((l) => [...l, String(e)]))
          }
        }}
      />
    </section>
  )
}
export function Profiler({ s }: { s: Stats }) {
  const { f } = s
  return (
    <pre className="stats">
      BUILDSHAFT {s.fps} FPS {(1000 / Math.max(1, s.fps)).toFixed(2)} ms
      <br />
      Tick {f.tick.toFixed(2)} Mesh {f.mesh.toFixed(2)} ms
      <br />
      Chunks {s.count}/{f.chunks} RAM {f.ram} MB
      <br />
      Draw {s.calls} XYZ {f.pos.map((v) => v.toFixed(1)).join(' ')}
    </pre>
  )
}
