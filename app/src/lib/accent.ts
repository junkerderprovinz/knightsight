import { setSystemAccent } from '@glimstone/core/appearance'
import { browserAccentWorks, watchBrowserAccent } from '@glimstone/core/browserAccent'

/**
 * Offers the system's own colour as an accent. The web views of macOS and
 * Linux name it to the page, WebView2 does not, so there the shell is asked,
 * again whenever the window comes back from the system's settings.
 */
export function watchSystemAccent(ask: () => Promise<string | null>): void {
  if (browserAccentWorks()) {
    watchBrowserAccent(setSystemAccent)
    return
  }
  // A shell that does not answer leaves the colour it gave last.
  const read = () => void ask().then((colour) => setSystemAccent(colour ?? undefined), () => {})
  read()
  addEventListener('focus', read)
}
