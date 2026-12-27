// Keep this in sync with output::single_line, including Unicode paragraph breaks.
export function singleLine(text: string): string {
  // eslint-disable-next-line no-control-regex -- include the ASCII file, group and record separators
  return text.replace(/[\n\r\v\f\x1c-\x1e\u0085\u2028\u2029]+/g, ' ')
}

// Native selection copies outside Ask bypass the application's copy buttons.
export function copySingleLineSelection(event: ClipboardEvent) {
  if (event.defaultPrevented || !event.clipboardData) return
  const text = window.getSelection()?.toString()
  if (!text) return
  const plain = singleLine(text)
  if (plain === text) return
  event.clipboardData.setData('text/plain', plain)
  event.preventDefault()
}
