import { singleLine } from '../lib/singleLine'
import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { toast } from '../components/toast-service'

export function useCopyItem<T extends string | number>(duration: number) {
  const { t } = useTranslation()
  const [copiedId, setCopiedId] = useState<T | null>(null)
  const request = useRef(0)
  const timer = useRef<number | undefined>(undefined)
  useEffect(
    () => () => {
      request.current++
      window.clearTimeout(timer.current)
    },
    [],
  )

  async function copy(id: T, text: string) {
    const current = ++request.current
    try {
      await navigator.clipboard.writeText(singleLine(text))
      if (current !== request.current) return
      window.clearTimeout(timer.current)
      setCopiedId(id)
      timer.current = window.setTimeout(() => setCopiedId(null), duration)
    } catch {
      if (current !== request.current) return
      setCopiedId(null)
      toast.error(t('history.failedToCopy'))
    }
  }
  return { copiedId, copy }
}
