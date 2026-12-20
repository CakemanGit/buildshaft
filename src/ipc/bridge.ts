import { invoke } from '@tauri-apps/api/core'
export type Point = [number, number, number]
export interface Input {
  yaw: number
  pitch: number
  keys: number
  slot: number
}
export interface Effect {
  p: Point
  sound: string
  id: number
  walls: number
}
export interface Frame {
  corners: Point[]
  elapsed: number
  challenge: boolean
  replay: boolean
  error: string | null
  yaw: number
  pitch: number
  slot: number
  bag: { slots: Stack[]; hand: Stack; open: number; hunger: number }
  station: { slots: Stack[]; cook: number; fuel: number; fire: number } | null
  recipe: Stack
  armor: number
  entities: Actor[]
  player: {
    movement: {
      vel: Point
      grounded: boolean
      crouch: boolean
      stride: number
      fly: boolean
    }
    hp: number
    mode: string
    progress: number
    target: Point | null
  }
  events: Effect[]
  held: number
  pos: Point
  ticks: number
  radius: number
  updated: [number, number][]
  chunks: number
  tick: number
  mesh: number
  ram: number
}
export const frame = (input: Input) => invoke<Frame>('frame', { input })
export const command = (line: string) => invoke<string>('command', { line })
export const mesh = (x: number, z: number) =>
  invoke<ArrayBuffer>('mesh', { x, z })
export interface Stack {
  id: number
  n: number
  used: number
}
export interface Actor {
  uid: number
  kind: string
  p: Point
  v: Point
  swell: number
  item: Stack
}
export const slotAction = (index: number, right: boolean, shift: boolean) =>
  invoke<void>('slot', { index, right, shift })
export interface WorldEntry {
  name: string
  seed: string
  elapsed: number
  challenge: boolean
}
export const worlds = () => invoke<WorldEntry[]>('worlds')
export const enter = (name: string, seed: string, action: string) =>
  invoke<Input>('enter', { name, seed, action })
