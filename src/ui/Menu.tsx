import { useState, useEffect } from 'react'
import {
  Play,
  Plus,
  Mountain,
  Settings,
  ChevronLeft,
  Dices,
  Volume2,
  VolumeX,
  Keyboard,
  FolderOpen,
  Timer,
  RotateCcw,
  Archive,
  Save,
  LogOut,
  Check,
} from 'lucide-react'
import {
  command,
  worlds,
  enter,
  type Input,
  type WorldEntry,
} from '../ipc/bridge'
import type { AtlasBuilder } from '../engine/AtlasBuilder'
export interface Options {
  volume: number
  distance: number
  mode: number
  sensitivity: number
}
export const defaults: Options = {
  volume: 42,
  distance: 12,
  mode: 0,
  sensitivity: 14,
}
export const clock = (ticks: number) =>
  [
    Math.floor(ticks / 72000),
    Math.floor(ticks / 1200) % 60,
    Math.floor(ticks / 20) % 60,
  ]
    .map((v) => v.toString().padStart(2, '0'))
    .join(':')
const bind = [
  ['W A S D', 'Движение'],
  ['Мышь', 'Обзор после щелчка'],
  ['ЛКМ / ПКМ', 'Добыть или ударить / использовать'],
  ['Пробел', 'Прыжок или подъём'],
  ['Shift / Ctrl', 'Приседание / спринт'],
  ['1–9 / колесо', 'Выбор слота'],
  ['E / Q', 'Инвентарь / выбросить'],
  ['B', 'Отметить углы чертежа'],
  ['~ / Esc', 'Консоль / пауза'],
]
const seedOf = () => String(crypto.getRandomValues(new Uint32Array(1))[0])
interface Props {
  paused: boolean
  start: (key: Input) => void
  resume: () => void
  exit: () => void
  options: Options
  change: (o: Options) => void
  atlas: AtlasBuilder
  reload: () => void
}
export function Menu({
  paused,
  start,
  resume,
  exit,
  options: o,
  change,
  atlas,
  reload,
}: Props) {
  const [page, go] = useState('home'),
    [entries, list] = useState<WorldEntry[]>([]),
    [name, rename] = useState('Тихая долина'),
    [seed, roll] = useState('1847'),
    [trial, setTrial] = useState(false),
    [busy, wait] = useState(false),
    [error, fail] = useState(''),
    [notice, note] = useState('')
  const back = () => {
    go('home')
    fail('')
    note('')
  }
  useEffect(() => {
    if (!paused)
      void worlds()
        .then((data) => {
          list(data)
          if (data.length) rename('Мир ' + (data.length + 1))
        })
        .catch((e) => fail(String(e)))
  }, [paused])
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.code === 'Escape' && !busy) {
        e.stopPropagation()
        if (page !== 'home') back()
        else if (paused) resume()
      }
    }
    window.addEventListener('keydown', key, true)
    return () => window.removeEventListener('keydown', key, true)
  }, [page, busy, paused, resume])
  async function launch(n: string, s: string, action: string) {
    if (busy) return
    wait(true)
    fail('')
    try {
      const input = await enter(n, s, action)
      await command('/radius ' + o.distance)
      start(input)
    } catch (e) {
      fail(String(e))
      wait(false)
    }
  }
  const slider = (
    label: string,
    k: 'volume' | 'sensitivity' | 'distance',
    min: number,
    max: number,
  ) => (
    <label>
      {label} <span>{o[k]}</span>
      <input
        type="range"
        min={min}
        max={max}
        value={o[k]}
        onChange={(e) => change({ ...o, [k]: Number(e.target.value) })}
      />
    </label>
  )
  const nav = (label: string) => (
    <div className="nav">
      <button type="button" className="action" onClick={back}>
        <ChevronLeft />
      </button>
      <h2>{label}</h2>
    </div>
  )
  const recent = entries[0]
  return (
    <main className={paused ? 'veil pause' : 'menu'}>
      {page === 'home' && !paused && (
        <>
          <div className="skyglow" />
          <div className="brand">
            <div className="crest">
              <i />
              <img src="/favicon.ico" alt="" />
              <i />
            </div>
            <h1>
              BUILD<span>SHAFT</span>
            </h1>
          </div>
          <div className="homebuttons">
            {recent ? (
              <button
                className="btn gold"
                onClick={() => void launch(recent.name, recent.seed, 'load')}
              >
                <Play fill="currentColor" />
                Продолжить
              </button>
            ) : (
              <button className="btn gold" onClick={() => go('new')}>
                <Plus strokeWidth={3} />
                Новый мир
              </button>
            )}
            <button className="btn" onClick={() => go('worlds')}>
              <FolderOpen />
              Мои миры
            </button>
            <button className="btn" onClick={() => go('settings')}>
              <Settings />
              Настройки
            </button>
          </div>
          <div className="version">v0.1.0</div>
          <div className="quick">
            <button title="Управление" onClick={() => go('keys')}>
              <Keyboard />
              Управление
            </button>
            <button
              title="Звук"
              onClick={() => change({ ...o, volume: o.volume ? 0 : 42 })}
            >
              {o.volume ? <Volume2 /> : <VolumeX />}
            </button>
          </div>
        </>
      )}
      {page === 'home' && paused && (
        <div className="panel pausepanel">
          <h2>Пауза</h2>
          <button className="btn gold" onClick={resume}>
            <Play />
            Продолжить
          </button>
          <button className="btn" onClick={() => go('settings')}>
            <Settings />
            Настройки
          </button>
          <button className="btn" onClick={() => go('keys')}>
            <Keyboard />
            Управление
          </button>
          <button
            className="btn"
            onClick={() =>
              void command('/save')
                .then(() => note('Мир сохранён'))
                .catch((e) => fail(String(e)))
            }
          >
            <Save />
            Сохранить
          </button>
          <button className="btn" onClick={exit}>
            <LogOut />В главное меню
          </button>
        </div>
      )}
      {page === 'worlds' && (
        <div className="panel">
          {nav('Мои миры')}
          <div className="saved">
            {entries.map((v) => (
              <div key={v.name} className="saveitem">
                <button onClick={() => void launch(v.name, v.seed, 'load')}>
                  <Mountain size={30} />
                  <div className="text-left flex-1">
                    <b>{v.name}</b>
                    <small>
                      Сид {v.seed} · {clock(v.elapsed)}
                    </small>
                  </div>
                  <Play size={18} />
                </button>
                {v.challenge && (
                  <button
                    title="Воспроизвести забег"
                    onClick={() => void launch(v.name, v.seed, 'replay')}
                  >
                    <RotateCcw />
                  </button>
                )}
              </div>
            ))}
            {!entries.length && (
              <div className="empty">
                <Mountain size={55} />
                <p>Сохранённых миров пока нет</p>
              </div>
            )}
          </div>
          <button className="btn gold" onClick={() => go('new')}>
            <Plus />
            Новый мир
          </button>
        </div>
      )}
      {page === 'new' && (
        <form
          className="panel"
          onSubmit={(e) => {
            e.preventDefault()
            void launch(name, seed || seedOf(), trial ? 'challenge' : 'create')
          }}
        >
          {nav('Новый мир')}
          <label>
            Название
            <input
              value={name}
              onChange={(e) => rename(e.target.value)}
              maxLength={36}
              required
            />
          </label>
          <label>
            Сид мира
            <div className="flex gap-2">
              <input
                inputMode="numeric"
                value={seed}
                onChange={(e) => roll(e.target.value)}
              />
              <button
                type="button"
                className="action"
                title="Случайный сид"
                onClick={() => roll(seedOf())}
              >
                <Dices />
              </button>
            </div>
          </label>
          <button
            type="button"
            onClick={() => setTrial(!trial)}
            className={'trial ' + (trial ? 'on' : '')}
          >
            <Timer />
            <div>
              Испытание на время<small>Запись забега и воспроизведение</small>
            </div>
            <span>{trial && <Check size={17} />}</span>
          </button>
          <button className="btn gold" disabled={busy}>
            <Play fill="currentColor" />
            Создать мир
          </button>
        </form>
      )}
      {page === 'settings' && (
        <div className="panel">
          {nav('Настройки')}
          <label>
            Стиль графики
            <select
              value={o.mode}
              onChange={(e) => change({ ...o, mode: Number(e.target.value) })}
            >
              {['Vanilla Crisp', 'Stylized', 'Retro CRT'].map((label, i) => (
                <option key={label} value={i}>
                  {label}
                </option>
              ))}
            </select>
          </label>
          {slider('Дальность в чанках', 'distance', 2, 16)}
          {slider('Чувствительность мыши', 'sensitivity', 3, 38)}
          {slider('Громкость', 'volume', 0, 100)}
          <label className="btn">
            <Archive />
            Загрузить ZIP с текстурами
            <input
              type="file"
              accept=".zip"
              hidden
              onChange={(e) => {
                const file = e.target.files?.[0]
                if (file)
                  void atlas
                    .load(file)
                    .then(() => {
                      reload()
                      note('Атлас обновлён')
                    })
                    .catch((e) => fail(String(e)))
              }}
            />
          </label>
        </div>
      )}
      {page === 'keys' && (
        <div className="panel">
          {nav('Управление')}
          {bind.map(([a, b]) => (
            <div className="keyhelp" key={a}>
              <kbd>{a}</kbd>
              <span>{b}</span>
            </div>
          ))}
        </div>
      )}
      {(error || notice) && (
        <button
          className="notice"
          onClick={() => {
            fail('')
            note('')
          }}
        >
          {error || notice}
        </button>
      )}
      {busy && (
        <div className="veil">
          <div className="loading">
            <Mountain size={42} />
            Загрузка мира…
          </div>
        </div>
      )}
    </main>
  )
}
