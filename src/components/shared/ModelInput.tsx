import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { Check, ChevronDown } from 'lucide-react'
import { isAnchorClipped } from '../../lib/anchorVisibility'
import { useModalPopoverLayer } from './modalLayer'

interface Props {
  label: string
  value: string
  models: string[]
  onChange: (value: string) => void
  placeholder?: string
  openRequest?: number
}

export function ModelInput({
  label,
  value,
  models,
  onChange,
  placeholder,
  openRequest = 0,
}: Props) {
  const menuLayer = useModalPopoverLayer()
  const [menu, setMenu] = useState<'all' | 'filtered' | null>(null)
  const [highlight, setHighlight] = useState<{ model: string | null; value: string } | null>(null)
  const [previousValue, setPreviousValue] = useState(value)
  if (previousValue !== value) {
    setPreviousValue(value)
    setHighlight(null)
  }
  const [position, setPosition] = useState({ left: 0, top: 0, width: 0, height: 240 })
  const inputRef = useRef<HTMLInputElement>(null)
  const menuRef = useRef<HTMLUListElement>(null)
  const listId = useId()
  const query = value.trim().toLowerCase()
  const uniqueModels = useMemo(() => [...new Set(models)], [models])
  const candidates = useMemo(
    () =>
      menu === 'all' || !query || uniqueModels.includes(value)
        ? uniqueModels
        : uniqueModels.filter((model) => model.toLowerCase().includes(query)),
    [menu, query, uniqueModels, value],
  )
  const visible = menu !== null && candidates.length > 0
  const highlightedIndex =
    highlight?.value === value && highlight.model !== null
      ? candidates.indexOf(highlight.model)
      : -1
  const activeIndex =
    highlightedIndex >= 0 ? highlightedIndex : Math.max(0, candidates.indexOf(value))
  const setActiveModel = (model: string | null) => setHighlight({ model, value })

  const showAll = () => {
    inputRef.current?.focus()
    setHighlight(null)
    setMenu('all')
  }
  const previousRequest = useRef(openRequest)
  useEffect(() => {
    if (openRequest > previousRequest.current) showAll()
    previousRequest.current = openRequest
  }, [openRequest])

  useLayoutEffect(() => {
    if (!visible) return
    const place = () => {
      const bounds = inputRef.current?.getBoundingClientRect()
      if (!bounds) return
      if (inputRef.current && isAnchorClipped(inputRef.current)) {
        setMenu(null)
        return
      }
      const below = window.innerHeight - bounds.bottom - 12
      const above = bounds.top - 12
      const desired = Math.min(240, candidates.length * 34 + 8)
      const up = below < desired && above > below
      const height = Math.max(0, Math.min(desired, up ? above : below))
      const width = Math.min(bounds.width, Math.max(0, window.innerWidth - 16))
      setPosition({
        left: Math.max(8, Math.min(bounds.left, window.innerWidth - width - 8)),
        top: up ? bounds.top - height - 4 : bounds.bottom + 4,
        width,
        height,
      })
    }
    place()
    window.addEventListener('resize', place)
    window.addEventListener('scroll', place, true)
    return () => {
      window.removeEventListener('resize', place)
      window.removeEventListener('scroll', place, true)
    }
  }, [visible, candidates.length])

  useEffect(() => {
    if (!visible) return
    const dismiss = (event: PointerEvent) => {
      if (!(event.target instanceof Node)) return
      if (
        inputRef.current?.parentElement?.contains(event.target) ||
        menuRef.current?.contains(event.target)
      )
        return
      setMenu(null)
    }
    document.addEventListener('pointerdown', dismiss)
    return () => document.removeEventListener('pointerdown', dismiss)
  }, [visible])

  useEffect(() => {
    if (!visible) return
    menuRef.current?.children[activeIndex]?.scrollIntoView?.({ block: 'nearest' })
  }, [activeIndex, visible])

  const choose = (model: string) => {
    if (model !== value) onChange(model)
    inputRef.current?.focus()
    setMenu(null)
  }

  return (
    <div className="relative min-w-0 flex-1">
      <input
        ref={inputRef}
        role="combobox"
        aria-label={label}
        aria-autocomplete="list"
        aria-expanded={visible}
        aria-controls={visible ? listId : undefined}
        aria-activedescendant={visible ? `${listId}-${activeIndex}` : undefined}
        value={value}
        placeholder={placeholder}
        className={`field-control ${models.length ? 'field-control-with-action' : ''}`}
        onFocus={() => {
          setHighlight(null)
          setMenu('filtered')
        }}
        onClick={showAll}
        onBlur={() => setMenu(null)}
        onChange={(event) => {
          onChange(event.target.value)
          setActiveModel(null)
          setMenu('filtered')
        }}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return
          if (visible && (event.key === 'PageDown' || event.key === 'PageUp')) {
            if (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return
            event.preventDefault()
            const rows = Math.max(1, Math.floor((position.height - 8) / 34))
            const next = activeIndex + (event.key === 'PageDown' ? rows : -rows)
            setActiveModel(candidates[Math.max(0, Math.min(next, candidates.length - 1))])
          } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            if (event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return
            if (!models.length) return
            event.preventDefault()
            if (!candidates.length) return showAll()
            const delta = event.key === 'ArrowDown' ? 1 : -1
            const nextIndex = visible
              ? (activeIndex + delta + candidates.length) % candidates.length
              : Math.max(0, candidates.indexOf(value))
            setActiveModel(candidates[nextIndex] ?? null)
            if (!visible) setMenu('filtered')
          } else if (event.key === 'Enter' && visible) {
            event.preventDefault()
            choose(candidates[activeIndex])
          } else if (event.key === 'Escape' && visible) {
            event.preventDefault()
            event.stopPropagation()
            setMenu(null)
          } else if (event.key === 'Tab') {
            setMenu(null)
          }
        }}
      />
      {models.length > 0 && (
        <button
          type="button"
          tabIndex={-1}
          title={label}
          aria-haspopup="listbox"
          aria-expanded={visible}
          aria-controls={visible ? listId : undefined}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => {
            if (visible && candidates.length === uniqueModels.length) setMenu(null)
            else showAll()
          }}
          className="absolute inset-y-0 right-0 grid w-10 cursor-pointer place-items-center border-none bg-transparent text-text-secondary hover:text-text-primary"
        >
          <ChevronDown
            size={16}
            className={`transition-transform ${visible ? 'rotate-180' : ''}`}
          />
        </button>
      )}
      {visible &&
        createPortal(
          <ul
            ref={menuRef}
            id={listId}
            role="listbox"
            aria-label={label}
            onMouseDown={(event) => event.preventDefault()}
            data-select-menu=""
            className="surface-popover fixed z-[91] m-0 list-none overflow-y-auto p-1"
            style={{
              left: position.left,
              zIndex: menuLayer,
              top: position.top,
              width: position.width,
              maxHeight: position.height,
            }}
          >
            {candidates.map((model, index) => (
              <li
                key={model}
                id={`${listId}-${index}`}
                role="option"
                aria-selected={model === value}
                title={model}
                onMouseEnter={() => setActiveModel(model)}
                onClick={() => choose(model)}
                className={`flex cursor-pointer items-center gap-2 rounded-[4px] px-2 py-1.5 text-[14px] leading-5 ${
                  model === value
                    ? 'bg-fill-selected text-text-primary'
                    : index === activeIndex
                      ? 'bg-fill-hover text-text-primary'
                      : 'text-text-secondary'
                }`}
              >
                <span className="min-w-0 flex-1 truncate">{model}</span>
                {model === value && <Check size={14} className="shrink-0" />}
              </li>
            ))}
          </ul>,
          document.body,
        )}
    </div>
  )
}
