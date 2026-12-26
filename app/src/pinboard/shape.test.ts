import { describe, expect, it } from 'vitest'
import { solidsOf } from './shape'

interface Fake {
  box: [number, number, number, number]
  children?: Fake[]
  passes?: boolean
}

function element({ box: [left, top, width, height], children = [], passes = false }: Fake): Element {
  return {
    passes,
    children: children.map(element),
    getBoundingClientRect: () => ({ left, top, width, height, right: left + width, bottom: top + height }),
  } as unknown as Element
}

const passes = (el: Element) => (el as unknown as { passes: boolean }).passes

describe('the shape of the bar', () => {
  it('takes each element as a box in whole pixels', () => {
    const solids = solidsOf([element({ box: [0, 0, 600.4, 56] }), element({ box: [10.5, 72.2, 300, 200] })], passes)
    expect(solids).toEqual([
      { x: 0, y: 0, width: 601, height: 56 },
      { x: 10, y: 72, width: 301, height: 201 },
    ])
  })

  it('looks into an element that lets the mouse through', () => {
    const layer = element({ box: [0, 0, 760, 480], passes: true, children: [{ box: [500, 60, 200, 90] }, { box: [0, 0, 0, 0] }] })
    expect(solidsOf([layer], passes)).toEqual([{ x: 500, y: 60, width: 200, height: 90 }])
  })

  it('leaves out what has no size', () => {
    expect(solidsOf([element({ box: [40, 40, 0, 20] })], passes)).toEqual([])
  })
})
