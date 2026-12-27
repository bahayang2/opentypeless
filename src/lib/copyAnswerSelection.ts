import { answerClipboardFormats } from './renderedAnswerText'
import { singleLine } from './singleLine'

const CITATION_SELECTOR = '[data-citation-group="true"]'

function citationAncestor(node: Node): Element | null {
  return (node instanceof Element ? node : node.parentElement)?.closest(CITATION_SELECTOR) ?? null
}

export function copyAnswerSelection(
  root: HTMLElement,
  clipboard: Pick<DataTransfer, 'setData'> | null,
): boolean {
  const selection = root.ownerDocument.defaultView?.getSelection()
  if (!clipboard || !selection || selection.rangeCount !== 1 || selection.isCollapsed) return false
  const range = selection.getRangeAt(0)
  if (!root.contains(range.startContainer) || !root.contains(range.endContainer)) return false
  const cleanRange = range.cloneRange()
  const startControl = citationAncestor(range.startContainer)
  const endControl = citationAncestor(range.endContainer)
  const clean = root.ownerDocument.createElement('div')
  if (!startControl || startControl !== endControl) {
    if (startControl) cleanRange.setStartAfter(startControl)
    if (endControl) cleanRange.setEndBefore(endControl)
    clean.append(cleanRange.cloneContents())
    const citations = clean.querySelectorAll(CITATION_SELECTOR)
    if (
      !startControl &&
      !endControl &&
      !citations.length &&
      !clean.children.length &&
      singleLine(clean.textContent ?? '') === clean.textContent
    )
      return false
    citations.forEach((node) => node.remove())
  }
  const { plain, html } = answerClipboardFormats(clean)
  clipboard.setData('text/plain', plain)
  clipboard.setData('text/html', html)
  return true
}
