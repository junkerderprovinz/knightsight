export type View = 'bar' | 'panel'

// The bar's window is see-through, and style.css keys the ground off this mark.
export function takeView(search: string): View {
  const view = new URLSearchParams(search).get('view') === 'bar' ? 'bar' : 'panel'
  document.documentElement.dataset.view = view
  return view
}
