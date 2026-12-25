<script lang="ts">
  import { AccentChoice, Card, FieldRow, InfoBubble, LanguagePicker, Selector, Toggle, useRainbow, type SelectorItem } from '@glimstone/svelte'
  import { LANGUAGES } from '@glimstone/core'
  import { LAYOUTS, MOTION_LEVELS, SHAPES, applyAccent, applyLayout, applyLight, applyMotion, applyRainbow, applyShape, rainbowState } from '@glimstone/core/appearance'
  import { GLYPH_STYLES, applyGlyphs } from '@glimstone/core/glyphStyle'
  import { LABEL_MODES, setLabelMode } from '@glimstone/core/controls'
  import type { Glyph } from '../lib/glyphs'
  import { LANGS, type Lang } from '../lib/i18n'
  import { GLYPH_STYLE_GLYPHS, LABEL_GLYPHS, LAYOUT_GLYPHS, LIGHT_GLYPHS, MOTION_GLYPHS, SHAPE_GLYPHS, THEME_GLYPHS, glyph } from '../lib/icons'
  import { lang, setLang, t, words } from '../lib/locale.svelte'
  import { applyTheme, look, persist, type Theme } from '../lib/look.svelte'
  import type { Key } from '../lib/strings'

  const rainbow = useRainbow()
  const languages = LANGUAGES.filter((option) => LANGS.includes(option.value as Lang))

  // Leaf, storm and stone are hidden levels that people find by tapping, so
  // they stay out of these rows.
  const shapes = SHAPES.filter((shape) => shape !== 'leaf')
  const motions = MOTION_LEVELS.filter((motion) => motion !== 'storm')
  const lights = ['off', 'edge', 'glow'] as const

  function items<V extends string>(ids: readonly V[], keys: Record<V, Key>, glyphs: Record<V, Glyph>): SelectorItem<V>[] {
    return ids.map((id) => ({ id, label: t(keys[id]), glyph: glyph(glyphs[id]) }))
  }

  const themeItems = $derived(items(['dark', 'light', 'system'] as Theme[], { dark: 'look.dark', light: 'look.light', system: 'look.system' }, THEME_GLYPHS))
  const shapeItems = $derived(items(shapes as ('round' | 'soft' | 'square')[], { round: 'look.round', soft: 'look.soft', square: 'look.square' }, SHAPE_GLYPHS))
  const motionItems = $derived(items(motions as ('off' | 'subtle' | 'wild')[], { off: 'look.motionOff', subtle: 'look.motionSubtle', wild: 'look.motionWild' }, MOTION_GLYPHS))
  const labelItems = $derived(
    items(LABEL_MODES, { text: 'look.labelText', textGlyph: 'look.labelTextGlyph', glyph: 'look.labelGlyph', reactive: 'look.labelReactive' }, LABEL_GLYPHS),
  )
  const glyphItems = $derived(items(GLYPH_STYLES, { filled: 'look.glyphsFilled', line: 'look.glyphsLine' }, GLYPH_STYLE_GLYPHS))
  const lightItems = $derived(items(lights, { off: 'look.lightOff', edge: 'look.lightEdge', glow: 'look.lightGlow' }, LIGHT_GLYPHS))
  const layoutWords = $derived(words().layout)
  const layoutItems = $derived(LAYOUTS.map((id) => ({ id, label: layoutWords[id], glyph: glyph(LAYOUT_GLYPHS[id]) })))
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
    <FieldRow label={t('look.shape')}>
      <Selector
        items={shapeItems}
        value={look.shape === 'leaf' ? 'soft' : look.shape}
        inline
        onChange={(shape) => {
          look.shape = shape
          applyShape(shape)
          persist()
        }}
      />
    </FieldRow>
    <FieldRow label={t('look.lighting')} hint={t('look.lightingHint')}>
      <Selector
        items={lightItems}
        value={look.light === 'stone' ? 'glow' : look.light}
        inline
        onChange={(light) => {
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
        value={look.motion === 'storm' ? 'wild' : look.motion}
        inline
        onChange={(motion) => {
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
    <FieldRow label={t('look.accent')}>
      {#snippet drawn()}
        <span class={{ 'is-dimmed': rainbow.current.on }}>{t('look.accent')}</span>
        {#if rainbow.current.on}<InfoBubble tip={t('look.accentRainbowHint')} />{/if}
      {/snippet}
      <div class={{ 'is-dimmed': rainbow.current.on }}>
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
    <FieldRow label={t('look.rainbow')} hint={t('look.rainbowHint')}>
      <Toggle
        checked={rainbow.current.on}
        onChange={(on) => {
          applyRainbow({ ...rainbowState(), on })
          persist()
        }}
      />
    </FieldRow>
    {#if rainbow.current.on}
      <FieldRow label={t('look.reactive')} hint={t('look.reactiveHint')}>
        <Toggle
          checked={rainbow.current.reactive}
          onChange={(reactive) => {
            applyRainbow({ ...rainbowState(), reactive })
            persist()
          }}
        />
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
</style>
