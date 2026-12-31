<script lang="ts">
  import { onMount } from 'svelte'
  import { AccentChoice, Card, FieldRow, LanguagePicker, Selector, Toggle, ToneChoice, useRainbow, type SelectorItem } from '@glimstone/svelte'
  import { LANGUAGES } from '@glimstone/core'
  import {
    DEFAULT_ACCENT,
    LAYOUTS,
    LIGHT_LEVELS,
    MOTION_LEVELS,
    RAINBOW,
    SHAPES,
    TONE_STRENGTHS,
    applyAccent,
    applyLayout,
    applyLight,
    applyMotion,
    applyRainbow,
    applyShape,
    applyTone,
    applyToneStrength,
    leafTap,
    rainbowState,
    stoneTap,
    stormTap,
    type RainbowState,
  } from '@glimstone/core/appearance'
  import { openColorPickerPopover } from '@glimstone/core/colorPicker'
  import { applyDisco, discoTap } from '@glimstone/core/disco'
  import { applyOled, darkShowing, oledRefusal, storedOled, watchDarkShowing } from '@glimstone/core/theme'
  import { GLYPH_STYLES, applyGlyphs } from '@glimstone/core/glyphStyle'
  import { LABEL_MODES, setLabelMode } from '@glimstone/core/controls'
  import type { Glyph } from '../lib/glyphs'
  import { LANGS, type Lang } from '../lib/i18n'
  import { GLYPH_STYLE_GLYPHS, LABEL_GLYPHS, LAYOUT_GLYPHS, LIGHT_GLYPHS, MOTION_GLYPHS, SHAPE_GLYPHS, THEME_GLYPHS, TONE_GLYPHS, glyph, resetGlyph } from '../lib/icons'
  import { lang, setLang, t, words } from '../lib/locale.svelte'
  import { applyTheme, look, persist, type Theme } from '../lib/look.svelte'
  import type { Key } from '../lib/strings'

  const rainbow = useRainbow()
  const languages = LANGUAGES.filter((option) => LANGS.includes(option.value as Lang))

  // Leaf, storm, stone and disco are hidden until somebody finds them by
  // tapping. What was found stays on offer while this page is open.
  const found = $state({ leaf: look.shape === 'leaf', storm: look.motion === 'storm', stone: look.light === 'stone', disco: look.disco })
  const taps = { leaf: { taps: 0 }, storm: { taps: 0 }, stone: { taps: 0 }, disco: { taps: 0, last: 0 } }

  function items<V extends string>(ids: readonly V[], keys: Record<V, Key>, glyphs: Record<V, Glyph>): SelectorItem<V>[] {
    return ids.map((id) => ({ id, label: t(keys[id]), glyph: glyph(glyphs[id]) }))
  }

  const themeItems = $derived(items(['dark', 'light', 'system'] as Theme[], { dark: 'look.dark', light: 'look.light', system: 'look.system' }, THEME_GLYPHS))
  const shapeItems = $derived(items(found.leaf ? [...SHAPES, 'leaf' as const] : SHAPES, { round: 'look.round', soft: 'look.soft', square: 'look.square', leaf: 'look.leaf' }, SHAPE_GLYPHS))
  const motionItems = $derived(
    items(found.storm ? [...MOTION_LEVELS, 'storm' as const] : MOTION_LEVELS, { off: 'look.motionOff', subtle: 'look.motionSubtle', wild: 'look.motionWild', storm: 'look.motionStorm' }, MOTION_GLYPHS),
  )
  const labelItems = $derived(
    items(LABEL_MODES, { text: 'look.labelText', textGlyph: 'look.labelTextGlyph', glyph: 'look.labelGlyph', reactive: 'look.labelReactive' }, LABEL_GLYPHS),
  )
  const glyphItems = $derived(items(GLYPH_STYLES, { filled: 'look.glyphsFilled', line: 'look.glyphsLine' }, GLYPH_STYLE_GLYPHS))
  const lightItems = $derived(
    items(found.stone ? [...LIGHT_LEVELS, 'stone' as const] : LIGHT_LEVELS, { off: 'look.lightOff', edge: 'look.lightEdge', glow: 'look.lightGlow', stone: 'look.lightStone' }, LIGHT_GLYPHS),
  )
  const layoutWords = $derived(words().layout)
  const layoutItems = $derived(LAYOUTS.map((id) => ({ id, label: layoutWords[id], glyph: glyph(LAYOUT_GLYPHS[id]) })))
  const toneWords = $derived(words().tone)
  const toneItems = $derived(TONE_STRENGTHS.map((id) => ({ id, label: toneWords[id], glyph: glyph(TONE_GLYPHS[id]) })))

  let oled = $state(storedOled())
  let dark = $state(darkShowing())
  onMount(() => watchDarkShowing((now) => (dark = now)))
  const refused = $derived(oledRefusal(look.theme, { sentence: t('look.oledLight'), dark: t('look.dark'), system: t('look.system'), light: t('look.light') }))

  // applyRainbow takes what is left out from the defaults, so the whole
  // current state goes along.
  function setRainbow(change: Partial<RainbowState>): void {
    applyRainbow({ ...rainbowState(), ...change })
    applyDisco(look.disco)
    persist()
  }

  function setDisco(on: boolean): void {
    look.disco = on
    applyDisco(on)
    persist()
  }

  function editPalette(at: number, swatch: HTMLElement): void {
    const palette = [...rainbowState().palette]
    openColorPickerPopover(swatch, palette[at] ?? DEFAULT_ACCENT, (hex) => {
      palette[at] = hex
      setRainbow({ palette: [...palette] })
    })
  }
</script>

<Card title={t('look.title')} hueIndex={0}>
  <div class="rows">
    <FieldRow label={t('look.language')}>
      <LanguagePicker value={lang()} {languages} width="hug" onChange={(code) => setLang(code as Lang)} />
    </FieldRow>
    <FieldRow label={t('look.theme')}>
      <Selector
        items={themeItems}
        value={look.theme}
        inline
        onChange={(theme) => {
          look.theme = theme
          applyTheme(theme)
          persist()
        }}
      />
    </FieldRow>
    <FieldRow label={t('look.oled')} hint={t('look.oledHint')}>
      {#snippet drawn()}<span class={{ 'is-dimmed': !dark }}>{t('look.oled')}</span>{/snippet}
      <Toggle
        checked={oled}
        {...refused ? { refused } : {}}
        onChange={(on) => {
          oled = on
          applyOled(on)
        }}
      />
    </FieldRow>
    <FieldRow label={toneWords.label} hint={toneWords.hint}>
      <Selector
        items={toneItems}
        value={look.toneStrength}
        inline
        onChange={(strength) => {
          look.toneStrength = strength
          applyToneStrength(strength)
          persist()
        }}
      />
    </FieldRow>
    <FieldRow label={t('look.shape')}>
      <Selector
        items={shapeItems}
        value={look.shape}
        inline
        onChange={(tapped) => {
          const shape = leafTap(taps.leaf, tapped, look.shape) ?? tapped
          if (shape === 'leaf') found.leaf = true
          look.shape = shape
          applyShape(shape)
          persist()
        }}
      />
    </FieldRow>
    <FieldRow label={t('look.lighting')} hint={t('look.lightingHint')}>
      <Selector
        items={lightItems}
        value={look.light}
        inline
        onChange={(tapped) => {
          const light = stoneTap(taps.stone, tapped, look.light) ?? tapped
          if (light === 'stone') found.stone = true
          look.light = light
          applyLight(light)
          persist()
        }}
      />
    </FieldRow>
    <FieldRow label={t('look.glyphs')}>
      <Selector
        items={glyphItems}
        value={look.glyphs}
        inline
        onChange={(style) => {
          look.glyphs = style
          applyGlyphs(style)
          persist()
        }}
      />
    </FieldRow>
    <FieldRow label={t('look.motion')} hint={t('look.motionHint')}>
      <Selector
        items={motionItems}
        value={look.motion}
        inline
        onChange={(tapped) => {
          const motion = stormTap(taps.storm, tapped, look.motion) ?? tapped
          if (motion === 'storm') found.storm = true
          look.motion = motion
          applyMotion(motion)
          persist()
        }}
      />
    </FieldRow>
    <FieldRow label={t('look.labels')} hint={t('look.labelsHint')}>
      <Selector
        items={labelItems}
        value={look.labels}
        inline
        onChange={(mode) => {
          look.labels = mode
          setLabelMode('buttons', mode)
        }}
      />
    </FieldRow>
    <FieldRow label={layoutWords.label} hint={layoutWords.hint}>
      <Selector
        items={layoutItems}
        value={look.layout}
        inline
        onChange={(layout) => {
          look.layout = layout
          applyLayout(layout)
          persist()
        }}
      />
    </FieldRow>
  </div>
</Card>

<Card title={t('look.colours')} hueIndex={1}>
  <div class="rows">
    <FieldRow label={t('look.accent')} {...rainbow.current.on ? { hint: t('look.accentRainbowHint') } : {}}>
      {#snippet drawn()}<span class={{ 'is-dimmed': rainbow.current.on }}>{t('look.accent')}</span>{/snippet}
      <div class={{ 'is-dimmed': rainbow.current.on }} inert={rainbow.current.on}>
        <AccentChoice
          label={t('look.accent')}
          value={look.accent}
          text={words().accentChoice}
          onChange={(accent) => {
            look.accent = accent
            applyAccent(accent || undefined)
            persist()
          }}
        />
      </div>
    </FieldRow>
    <FieldRow label={toneWords.label}>
      <ToneChoice
        label={toneWords.label}
        value={look.tone}
        text={words().toneChoice}
        onChange={(tone) => {
          look.tone = tone ?? ''
          applyTone(tone)
          persist()
        }}
      />
    </FieldRow>
    <FieldRow label={t('look.rainbow')} hint={t('look.rainbowHint')}>
      <Toggle
        checked={rainbow.current.on}
        onChange={(on) => {
          if (discoTap(taps.disco, on, { now: performance.now() })) {
            found.disco = true
            look.disco = true
          }
          setRainbow({ on })
        }}
      />
    </FieldRow>
    {#if rainbow.current.on}
      <FieldRow label={t('look.reactive')} hint={t('look.reactiveHint')}>
        <Toggle checked={rainbow.current.reactive} onChange={(reactive) => setRainbow({ reactive })} />
      </FieldRow>
      <FieldRow label={t('look.rotate')} hint={t('look.rotateHint')}>
        <Toggle checked={rainbow.current.rotate} onChange={(rotate) => setRainbow({ rotate, seed: rotate ? 1 : 0 })} />
      </FieldRow>
      {#if found.disco}
        <FieldRow label={t('look.disco')} hint={t('look.discoHint')}>
          <Toggle checked={look.disco} onChange={setDisco} />
        </FieldRow>
      {/if}
      <FieldRow label={t('look.palette')} hint={t('look.paletteHint')}>
        <div class="glim-hue-choice palette" role="group" aria-label={t('look.palette')}>
          {#each rainbow.current.palette as hex, at (at)}
            <button type="button" class="glim-hue-disc" data-tip={hex.toUpperCase()} aria-label={hex.toUpperCase()} onclick={(event) => editPalette(at, event.currentTarget)}>
              <span style:background={hex}></span>
            </button>
          {/each}
          <button type="button" class="reset" data-tip={t('look.paletteReset')} aria-label={t('look.paletteReset')} onclick={() => setRainbow({ palette: [...RAINBOW] })}>
            {@render resetGlyph()}
          </button>
        </div>
      </FieldRow>
    {/if}
  </div>
</Card>

<style>
  .rows {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
  }

  .is-dimmed {
    opacity: 0.5;
  }

  .reset {
    appearance: none;
    display: grid;
    place-items: center;
    width: 2rem;
    height: 2rem;
    padding: 0;
    border: none;
    border-radius: var(--radius-pill);
    cursor: pointer;
    background-color: var(--stone-surface3);
    color: var(--stone-text-sub);
  }

  .reset:hover {
    background-color: var(--hover-raised);
    color: var(--accent-glyph);
  }

  .reset :global(svg) {
    width: 1rem;
    height: 1rem;
  }
</style>
