import { useEffect, useState } from 'react'
import { getBuiltinPrompts } from '../lib/tauri'

export function useBuiltinScenePrompts(language: string, browserPreview = false) {
  const native = !browserPreview && typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
  const [result, setResult] = useState<{
    language: string
    prompts: Record<string, string> | null
  } | null>(null)

  useEffect(() => {
    if (browserPreview) return
    let active = true
    async function load() {
      try {
        const prompts = await getBuiltinPrompts(language)
        if (active) setResult({ language, prompts })
      } catch {
        if (active && native) setResult({ language, prompts: null })
      }
    }
    void load()
    return () => {
      active = false
    }
  }, [browserPreview, language, native])

  const current = !browserPreview && result?.language === language ? result : null
  return { native, prompts: current?.prompts, failed: current?.prompts === null }
}
