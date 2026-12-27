export function navigateDictionaryMenu(event: React.KeyboardEvent<HTMLDivElement>) {
  if (event.nativeEvent.isComposing) return
  const items = event.currentTarget.querySelectorAll<HTMLButtonElement>('[role="menuitem"]')
  const index = Array.from(items).findIndex((item) => item === document.activeElement)
  let next: number
  switch (event.key) {
    case 'Home':
      next = 0
      break
    case 'End':
      next = items.length - 1
      break
    case 'ArrowUp':
      next = (index + items.length - 1) % items.length
      break
    case 'ArrowDown':
      next = (index + 1) % items.length
      break
    default:
      return
  }
  event.preventDefault()
  items[next]?.focus()
}
