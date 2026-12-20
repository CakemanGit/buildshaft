import { useRef, useState, type CSSProperties } from 'react'
import {
  Heart,
  Shield,
  Drumstick,
  ArrowRight,
  Flame,
  X,
  Backpack,
} from 'lucide-react'
import { catalog, tile } from '../engine/AtlasBuilder'
import { slotAction, type Frame, type Stack } from '../ipc/bridge'
export const itemName = (id?: number) => catalog.find((x) => x.id === id)?.name
function Item({ v }: { v?: Stack }) {
  if (!v?.n) return null
  const t = tile(v.id),
    item = catalog.find((i) => i.id === v.id)
  const style: CSSProperties = {
    backgroundPosition:
      ((t % 16) * 100) / 15 + '% ' + ((t >> 4) * 100) / 15 + '%',
  }
  const max =
    item && 'tool' in item && typeof item.tool === 'object'
      ? item.tool?.durability
      : item && 'armor' in item
        ? item.armor?.durability
        : 0
  return (
    <>
      <span className="item" style={style} />
      {v.n > 1 && <b>{v.n}</b>}
      {max && v.used > 0 ? (
        <i style={{ width: Math.max(0, 1 - v.used / max) * 80 + '%' }} />
      ) : null}
    </>
  )
}
export function Hud({ f, selected }: { f: Frame; selected: number }) {
  return (
    <>
      <div className="cross">+</div>
      <div className="hud">
        <div className="held">{f.held ? itemName(f.held) : ' '}</div>
        <div className="flex items-center justify-between mb-1.5">
          {(
            [
              [Heart, f.player.hp, '#ff6f61'],
              [Shield, f.armor, '#85cedf'],
              [Drumstick, f.bag.hunger, '#ffb755'],
            ] satisfies [typeof Heart, number, string][]
          ).map(([Icon, n, c]) => (
            <div className="flex items-center gap-1.5" key={c}>
              <Icon size={17} color={c} fill={c} />
              <span>{n}</span>
              <div className="meter">
                <div style={{ width: n * 5 + '%', background: c }} />
              </div>
            </div>
          ))}
        </div>
        <div className="row">
          {f.bag.slots.slice(0, 9).map((v, i) => (
            <div
              className={'slot ' + (selected === i ? 'selected' : '')}
              key={i}
            >
              <small>{i + 1}</small>
              <Item v={v} />
            </div>
          ))}
        </div>
      </div>
    </>
  )
}
export function Inventory({ f, close }: { f: Frame; close: () => void }) {
  const [mouse, move] = useState([0, 0]),
    down = useRef(-1)
  const { bag, station } = f
  const label =
    bag.open === 17
      ? 'Верстак'
      : bag.open === 18
        ? 'Печь'
        : bag.open === 19
          ? 'Сундук'
          : 'Инвентарь'
  const slot = (i: number) => {
    const v =
      i === 49 ? f.recipe : i >= 50 ? station?.slots[i - 50] : bag.slots[i]
    const title =
      itemName(v?.id) ??
      (i >= 36 && i < 40
        ? ['Шлем', 'Нагрудник', 'Поножи', 'Ботинки'][i - 36]
        : '')
    return (
      <button
        key={i}
        title={title}
        className="slot"
        onMouseDown={(e) => {
          down.current = e.shiftKey ? -1 : i
          void slotAction(i, e.button === 2, e.shiftKey)
        }}
        onMouseUp={(e) => {
          if (down.current >= 0 && down.current !== i)
            void slotAction(i, e.button === 2, false)
          down.current = -1
        }}
      >
        <Item v={v} />
        {i >= 36 && i < 40 && !v?.n && <Shield size={20} opacity={0.28} />}
      </button>
    )
  }
  const row = (from: number, n: number) => (
    <div className="row">
      {Array.from({ length: n }, (_, i) => slot(from + i))}
    </div>
  )
  const k = bag.open === 17 ? 3 : 2
  return (
    <div
      className="veil"
      onMouseMove={(e) => move([e.clientX, e.clientY])}
      onContextMenu={(e) => e.preventDefault()}
      onMouseUp={() => {
        down.current = -1
      }}
    >
      <section className="pack">
        <header className="flex justify-between items-center mb-4">
          <h2 className="flex items-center gap-2">
            <Backpack size={22} />
            {label}
          </h2>
          <button className="action" onClick={close}>
            <X size={18} />
          </button>
        </header>
        {station ? (
          bag.open === 18 ? (
            <div className="flex items-center justify-center gap-6">
              <div className="flex flex-col gap-2">
                {slot(50)}
                <Flame
                  size={20}
                  className="mx-auto"
                  color={station.fire ? '#ffab44' : '#78929a'}
                />
                {slot(51)}
              </div>
              <div className="w-28">
                <div className="meter w-full">
                  <div
                    style={{
                      background: '#f5b659',
                      width: station.cook / 2 + '%',
                    }}
                  />
                </div>
                <p className="text-center mt-2">
                  {Math.floor(station.cook / 2)} %
                </p>
              </div>
              {slot(52)}
            </div>
          ) : (
            <>
              {row(50, 9)}
              {row(59, 9)}
              {row(68, 9)}
            </>
          )
        ) : (
          <div className="flex gap-8 items-center justify-center">
            <div>
              <p>Броня</p>
              {row(36, 2)}
              {row(38, 2)}
            </div>
            <div>
              <p>Крафт</p>
              {Array.from({ length: k }, (_, i) => (
                <div key={i}>{row(40 + i * k, k)}</div>
              ))}
            </div>
            <ArrowRight />
            {slot(49)}
          </div>
        )}
        <p className="mt-4">Рюкзак</p>
        {row(9, 9)}
        {row(18, 9)}
        {row(27, 9)}
        <div className="mt-3">{row(0, 9)}</div>
        <footer className="mt-4 text-sm text-slate-300">
          ЛКМ · взять 　 ПКМ · разделить 　 Shift + клик · перенести
        </footer>
      </section>
      {bag.hand.n > 0 && (
        <div className="slot carried" style={{ left: mouse[0], top: mouse[1] }}>
          <Item v={bag.hand} />
        </div>
      )}
    </div>
  )
}
