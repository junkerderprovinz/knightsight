export type View = 'bar' | 'card' | 'panel'

// The bar's and the note card's windows are see-through, and style.css keys
// the ground off this mark.
export function takeView(search: string): View {
  const asked = new URLSearchParams(search).get('view')
  const view = asked === 'bar' || asked === 'card' ? asked : 'panel'
  document.documentElement.dataset.view = view
  return view
}

// macOS keeps its own title bar. On Linux the shell adds frame=system to the
// address where the desktop draws one.
export function drawsTitleBar(search: string, userAgent: string): boolean {
  return !userAgent.includes('Mac') && new URLSearchParams(search).get('frame') !== 'system'
}
