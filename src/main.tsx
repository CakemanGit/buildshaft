import { createRoot } from 'react-dom/client'
import { useEffect, useState, useRef } from 'react'
import { View, type Stats } from './engine/PlayCanvasApp'
import { AtlasBuilder } from './engine/AtlasBuilder'
import { Console, Profiler } from './ui/Console'
import { Hud, Inventory } from './ui/Inventory'
import { Menu, defaults, clock, type Options } from './ui/Menu'
import { command, type Input } from './ipc/bridge'
import './style.css'
const atlas = new AtlasBuilder()
const loadIcons = () =>
  document.documentElement.style.setProperty(
    '--atlas',
    'url(' + atlas.canvas.toDataURL() + ')',
  )
loadIcons()
function App() {
  const canvas = useRef<HTMLCanvasElement>(null),
    view = useRef<View | null>(null)
  const [initial, start] = useState<Input | null>(null),
    [pause, freeze] = useState(false),
    [stats, show] = useState<Stats>(),
    [problem, fail] = useState(''),
    [prof, toggle] = useState(false),
    [terminal, open] = useState(false),
    [tip, hint] = useState('')
  const [opts, change] = useState<Options>(() => {
    const o = { ...defaults }
    for (const k of Object.keys(o)) {
      const v = localStorage.getItem(k)
      if (v && Number.isFinite(Number(v))) Object.assign(o, { [k]: Number(v) })
    }
    return o
  })
  const close = () => {
    open(false)
    if (view.current?.f?.bag.open) void command('/close')
    view.current?.controls.capture()
  }
  const resume = () => {
    void command('/resume')
    freeze(false)
    view.current?.controls.capture()
  }
  const quit = () => {
    void command('/menu')
      .then(() => {
        start(null)
        freeze(false)
        show(undefined)
        fail('')
        open(false)
      })
      .catch((e) => fail(String(e)))
  }
  useEffect(() => {
    if (!canvas.current || !initial) return
    const game = new View(
      canvas.current,
      atlas,
      (s) => {
        show(s)
        if (s.f.bag.open && game.controls.active) game.controls.suspend()
        if (s.f.error) fail(s.f.error)
      },
      fail,
      initial,
    )
    view.current = game
    return () => {
      game.destroy()
      view.current = null
    }
  }, [initial])
  useEffect(() => {
    for (const [k, v] of Object.entries(opts))
      localStorage.setItem(k, String(v))
    const v = view.current
    if (v) {
      v.mode = opts.mode
      v.controls.sensitivity = opts.sensitivity * 0.01
      v.audio.volume = opts.volume * 0.01
      if (v.f && v.f.radius !== opts.distance)
        void command('/radius ' + opts.distance)
    }
  }, [opts, initial])
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.repeat || !initial || pause) return
      if (terminal) {
        if (e.code === 'Backquote' || e.code === 'Escape') {
          e.preventDefault()
          close()
        }
        return
      }
      if (e.code === 'KeyE' || e.code === 'Escape') {
        if (view.current?.f?.bag.open && !stats?.f.replay) close()
        else if (e.code === 'KeyE' && !stats?.f.replay)
          void command('/inventory')
        else if (e.code === 'Escape') {
          view.current?.controls.suspend()
          freeze(true)
          void command('/pause')
        }
      }
      if (e.code === 'KeyB' && !view.current?.f?.bag.open) {
        void command('/blueprint')
          .then(hint)
          .catch((e) => hint(String(e)))
        window.setTimeout(() => hint(''), 2800)
      }
      if (e.code === 'Backquote' && !view.current?.f?.bag.open) {
        e.preventDefault()
        view.current?.controls.suspend()
        open(true)
      }
    }
    window.addEventListener('keydown', key)
    return () => window.removeEventListener('keydown', key)
  }, [initial, pause, terminal, stats?.f.replay])
  return (
    <>
      {initial && (
        <>
          <canvas ref={canvas} />
          {stats && <Hud f={stats.f} selected={stats.f.slot} />}
          {prof && stats && <Profiler s={stats} />}
          {stats?.f.challenge && (
            <div className="timer">
              {stats.f.replay ? 'ПОВТОР' : 'ЗАБЕГ'}　{clock(stats.f.elapsed)}
            </div>
          )}
          {stats && stats.f.bag.open > 0 && (
            <Inventory f={stats.f} close={close} />
          )}
          {terminal && (
            <Console profile={() => toggle((t) => !t)} close={close} />
          )}
          {tip && <div className="notice">{tip}</div>}
          {(!stats || !stats.count) && (
            <div className="veil">
              <div className="loading">Строим ландшафт…</div>
            </div>
          )}
        </>
      )}
      {(!initial || pause) && (
        <Menu
          paused={pause}
          start={start}
          resume={resume}
          exit={quit}
          options={opts}
          change={change}
          atlas={atlas}
          reload={() => {
            loadIcons()
            view.current?.reload(atlas)
          }}
        />
      )}
      {problem && (
        <button onClick={() => fail('')} className="error">
          {problem}
        </button>
      )}
    </>
  )
}
const root = document.getElementById('root')
if (root) createRoot(root).render(<App />)
