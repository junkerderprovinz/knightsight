import '@fontsource-variable/ibm-plex-sans'
import '@fontsource-variable/noto-sans'
import './style.css'
import { mount } from 'svelte'
import { setGlyphResolver } from '@glimstone/svelte'
import { applyCachedAppearance, takePageHue } from '@glimstone/core/appearance'
import { applyStoredLabelModes } from '@glimstone/core/controls'
import { wireTooltips } from '@glimstone/core/tooltip'
import { applyStoredLook, rotateColours } from './lib/look.svelte'
import { lang } from './lib/locale.svelte'
import { glyphForKey } from './lib/icons'
import { takeView } from './lib/view'
import App from './App.svelte'

const root = document.getElementById('app')
if (!root) throw new Error('index.html has no #app')

const view = takeView(location.search)
applyCachedAppearance()
// The bar and the card are windows of their own on the same storage.
if (view === 'panel') rotateColours()
applyStoredLook()
applyStoredLabelModes()
document.documentElement.lang = lang()
setGlyphResolver(glyphForKey)
wireTooltips()
// Under the rainbow a button takes the colour of its place on the page once
// the pointer or the keyboard reaches it.
for (const type of ['pointerover', 'focusin'] as const) {
  document.addEventListener(type, (event) => {
    const button = event.target instanceof Element ? event.target.closest('.glim-btn-neutral, .glim-btn-subtle, .glim-btn-bare') : null
    if (button instanceof HTMLElement) takePageHue(button)
  })
}

mount(App, { target: root, props: { view } })
