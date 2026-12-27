import { singleLine } from './singleLine'
import { answerClipboardFormats } from './renderedAnswerText'

export async function copyAnswer(text: string, rendered?: HTMLElement | null): Promise<void> {
  if (rendered && typeof ClipboardItem !== 'undefined' && navigator.clipboard.write) {
    try {
      const clean = rendered.cloneNode(true) as HTMLElement
      clean.querySelectorAll('[data-citation-group="true"]').forEach((node) => node.remove())
      const { plain, html } = answerClipboardFormats(clean)
      await navigator.clipboard.write([
        new ClipboardItem({
          'text/html': new Blob([html], { type: 'text/html' }),
          'text/plain': new Blob([plain], { type: 'text/plain' }),
        }),
      ])
      return
    } catch {
      // Fall back to single-line Markdown when rich copying is unavailable.
    }
  }
  await navigator.clipboard.writeText(singleLine(text))
}
